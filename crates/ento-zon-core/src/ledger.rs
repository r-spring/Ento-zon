//! Deterministic pure ledger reducer for Ento-zon telemetry streams.
//! Zero floats, checked unsigned integer accounting, revision deduplication,
//! conflict quarantine, and delete tombstones.

use crate::codec::decode_frame_no_dups;
use crate::types::{
    CoreError, Effort, EvidenceKind, FrameValidation, InterruptionClass, MAX_COUNT, Metric, Role,
    Summary, TaskState, Verdict,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MAX_ACTIVE_RECORDS: usize = 4_096;
const MAX_REASONS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Topic {
    Lifecycle,
    Shape,
    Model,
    Usage,
    Outcome,
}

impl Topic {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "task.lifecycle" | "telemetry.lifecycle" => Some(Self::Lifecycle),
            "task.shape" | "telemetry.shape" => Some(Self::Shape),
            "run.model" | "telemetry.model" => Some(Self::Model),
            "turn.usage" | "telemetry.usage" => Some(Self::Usage),
            "task.outcome" | "telemetry.outcome" => Some(Self::Outcome),
            _ => None,
        }
    }

    const fn canonical_str(self) -> &'static str {
        match self {
            Self::Lifecycle => "telemetry.lifecycle",
            Self::Shape => "telemetry.shape",
            Self::Model => "telemetry.model",
            Self::Usage => "telemetry.usage",
            Self::Outcome => "telemetry.outcome",
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct EventKey {
    scope: String,
    grant_epoch: u64,
    event_id: String,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct CallKey {
    scope: String,
    grant_epoch: u64,
    task_id: String,
    run_id: String,
    call_id: String,
}

#[derive(Clone, Debug)]
struct UsageRecord {
    call_key: Option<CallKey>,
    input: Option<u64>,
    cache_read: Option<u64>,
    cache_write: Option<u64>,
    output: Option<u64>,
    reasoning: Option<u64>,
    reasoning_ms: Option<u64>,
}

#[derive(Clone, Debug)]
enum StoredPayload {
    Deleted,
    Lifecycle { elapsed_ms: Option<u64> },
    Shape,
    Model { served_effort: Option<String> },
    Usage(UsageRecord),
    Outcome { verdict: Verdict, check_pass_count: u64 },
}

#[derive(Clone, Debug)]
struct StoredEvent {
    revision: u64,
    digest: [u8; 32],
    payload: StoredPayload,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CheckedUsage {
    pub(crate) input: u64,
    pub(crate) cache_read: u64,
    pub(crate) cache_write: u64,
    pub(crate) output: u64,
    pub(crate) reasoning: u64,
    pub(crate) total: u64,
    pub(crate) fresh: u64,
    pub(crate) non_reasoning_output: u64,
}

pub(crate) fn check_usage_math(
    input: u64,
    cache_read: u64,
    cache_write: u64,
    output: u64,
    reasoning: u64,
) -> Result<CheckedUsage, CoreError> {
    if input > MAX_COUNT
        || cache_read > MAX_COUNT
        || cache_write > MAX_COUNT
        || output > MAX_COUNT
        || reasoning > MAX_COUNT
    {
        return Err(CoreError::Malformed("counter_out_of_range".to_owned()));
    }
    if input < cache_read {
        return Err(CoreError::Malformed("input_lt_cache_read".to_owned()));
    }
    if output < reasoning {
        return Err(CoreError::Malformed("output_lt_reasoning".to_owned()));
    }
    let total = input
        .checked_add(output)
        .ok_or_else(|| CoreError::Malformed("total_overflow".to_owned()))?;
    let uncached = input
        .checked_sub(cache_read)
        .ok_or_else(|| CoreError::Malformed("fresh_underflow".to_owned()))?;
    let fresh = uncached
        .checked_add(output)
        .ok_or_else(|| CoreError::Malformed("fresh_overflow".to_owned()))?;
    let non_reasoning_output = output
        .checked_sub(reasoning)
        .ok_or_else(|| CoreError::Malformed("non_reasoning_underflow".to_owned()))?;
    Ok(CheckedUsage {
        input,
        cache_read,
        cache_write,
        output,
        reasoning,
        total,
        fresh,
        non_reasoning_output,
    })
}

#[derive(Default)]
pub struct Ledger {
    events: BTreeMap<EventKey, StoredEvent>,
    quarantined: BTreeSet<EventKey>,
    validation: FrameValidation,
    gap_seen: bool,
}

impl Ledger {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn ingest_bytes(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let has_trailing_nl = bytes.ends_with(b"\n");
        let parts: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
        let complete_count = parts.len().saturating_sub(1);
        for part in &parts[..complete_count] {
            self.ingest_line(part);
        }
        if !has_trailing_nl {
            self.validation.frames = self.validation.frames.saturating_add(1);
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("missing_trailing_newline");
        }
    }

    pub fn ingest_line(&mut self, line: &[u8]) {
        self.validation.frames = self.validation.frames.saturating_add(1);
        let root = match decode_frame_no_dups(line) {
            Ok(v) => v,
            Err(
                CoreError::Resource(code)
                | CoreError::Malformed(code)
                | CoreError::Unsupported(code),
            ) => {
                self.validation.rejected = self.validation.rejected.saturating_add(1);
                self.push_reason(&code);
                return;
            }
        };

        let Some(env) = extract_envelope(&root) else {
            if self.try_handle_method_or_meta(&root) {
                return;
            }
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("invalid_envelope");
            return;
        };

        if let Some(kind) = env.payload.get("kind").and_then(Value::as_str)
            && matches!(kind, "coverage" | "gap" | "version")
        {
            self.handle_meta(kind);
            return;
        }

        let Some(topic) = Topic::parse(env.topic) else {
            self.validation.unsupported = self.validation.unsupported.saturating_add(1);
            self.push_reason("unsupported_topic");
            return;
        };

        if !matches!(env.op, "upsert" | "delete") {
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("invalid_op");
            return;
        }

        let Some(event_id) = env.event_id else {
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("missing_event_id");
            return;
        };
        if event_id.is_empty() || event_id.len() > 128 {
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("invalid_event_id");
            return;
        }
        let Some(revision) = env.revision else {
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("missing_revision");
            return;
        };
        if revision == 0 || revision > MAX_COUNT || env.grant_epoch > MAX_COUNT {
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("revision_out_of_range");
            return;
        }

        let key = EventKey {
            scope: env.scope.to_owned(),
            grant_epoch: env.grant_epoch,
            event_id: event_id.to_owned(),
        };
        if self.quarantined.contains(&key) {
            self.validation.conflicting = self.validation.conflicting.saturating_add(1);
            self.push_reason("quarantined_identity");
            return;
        }

        let digest = hash_canonical(topic, env.op, revision, env.task_id, env.payload);

        if let Some(existing) = self.events.get(&key) {
            if revision == existing.revision {
                if digest == existing.digest {
                    self.validation.duplicates = self.validation.duplicates.saturating_add(1);
                } else {
                    self.events.remove(&key);
                    self.quarantined.insert(key);
                    self.validation.conflicting = self.validation.conflicting.saturating_add(1);
                    self.push_reason("conflicting_revision");
                }
                return;
            }
            if revision < existing.revision {
                self.validation.stale = self.validation.stale.saturating_add(1);
                return;
            }
            let Some(expected_next) = existing.revision.checked_add(1) else {
                self.validation.rejected = self.validation.rejected.saturating_add(1);
                self.push_reason("revision_overflow");
                return;
            };
            if revision != expected_next {
                self.validation.held = self.validation.held.saturating_add(1);
                self.push_reason("skipped_revision");
                return;
            }
            let parsed = match parse_payload(topic, env.op, &key, env.task_id, env.payload) {
                Ok(p) => p,
                Err(code) => {
                    self.validation.rejected = self.validation.rejected.saturating_add(1);
                    self.push_reason(code);
                    return;
                }
            };
            self.events.insert(
                key,
                StoredEvent {
                    revision,
                    digest,
                    payload: parsed,
                },
            );
            self.validation.amendments = self.validation.amendments.saturating_add(1);
            self.validation.accepted = self.validation.accepted.saturating_add(1);
            return;
        }

        if revision != 1 {
            self.validation.held = self.validation.held.saturating_add(1);
            self.push_reason("missing_initial_revision");
            return;
        }
        if self.events.len().saturating_add(self.quarantined.len()) >= MAX_ACTIVE_RECORDS {
            self.validation.rejected = self.validation.rejected.saturating_add(1);
            self.push_reason("record_limit_exceeded");
            return;
        }
        let parsed = match parse_payload(topic, env.op, &key, env.task_id, env.payload) {
            Ok(p) => p,
            Err(code) => {
                self.validation.rejected = self.validation.rejected.saturating_add(1);
                self.push_reason(code);
                return;
            }
        };
        self.events.insert(
            key,
            StoredEvent {
                revision,
                digest,
                payload: parsed,
            },
        );
        self.validation.accepted = self.validation.accepted.saturating_add(1);
    }

    #[must_use]
    pub fn summarize(&self) -> Summary {
        let mut unique_events: u64 = 0;
        let mut call_keys: BTreeSet<&CallKey> = BTreeSet::new();
        let mut call_conflict = false;
        let mut agg_overflow = false;
        let mut saw_usage = false;

        let mut input_sum: Option<u64> = Some(0);
        let mut cache_read_sum: Option<u64> = Some(0);
        let mut cache_write_sum: Option<u64> = Some(0);
        let mut output_sum: Option<u64> = Some(0);
        let mut reasoning_sum: Option<u64> = Some(0);
        let mut reasoning_ms_sum: Option<u64> = Some(0);

        let mut task_elapsed_ms: Option<u64> = None;
        let mut served_effort: Option<String> = None;
        let mut served_effort_conflict = false;
        let mut verdict: Option<Verdict> = None;
        let mut verdict_conflict = false;
        let mut check_pass_count: u64 = 0;

        for event in self.events.values() {
            if matches!(event.payload, StoredPayload::Deleted) {
                continue;
            }
            unique_events = unique_events.saturating_add(1);
            match &event.payload {
                StoredPayload::Deleted | StoredPayload::Shape => {}
                StoredPayload::Lifecycle { elapsed_ms } => {
                    if let Some(ms) = elapsed_ms {
                        task_elapsed_ms = Some(task_elapsed_ms.map_or(*ms, |cur| cur.max(*ms)));
                    }
                }
                StoredPayload::Model {
                    served_effort: effort,
                } => {
                    if let Some(eff) = effort {
                        match &served_effort {
                            None => served_effort = Some(eff.clone()),
                            Some(cur) if cur != eff => served_effort_conflict = true,
                            Some(_) => {}
                        }
                    }
                }
                StoredPayload::Usage(u) => {
                    saw_usage = true;
                    if let Some(ck) = &u.call_key
                        && !call_keys.insert(ck)
                    {
                        call_conflict = true;
                    }
                    input_sum = accumulate_opt(input_sum, u.input, &mut agg_overflow);
                    cache_read_sum = accumulate_opt(cache_read_sum, u.cache_read, &mut agg_overflow);
                    cache_write_sum = accumulate_opt(cache_write_sum, u.cache_write, &mut agg_overflow);
                    output_sum = accumulate_opt(output_sum, u.output, &mut agg_overflow);
                    reasoning_sum = accumulate_opt(reasoning_sum, u.reasoning, &mut agg_overflow);
                    reasoning_ms_sum = accumulate_opt(reasoning_ms_sum, u.reasoning_ms, &mut agg_overflow);
                }
                StoredPayload::Outcome {
                    verdict: v,
                    check_pass_count: passes,
                } => {
                    match verdict {
                        None => verdict = Some(*v),
                        Some(cur) if cur != *v => verdict_conflict = true,
                        Some(_) => {}
                    }
                    match check_pass_count.checked_add(*passes) {
                        Some(next) => check_pass_count = next,
                        None => agg_overflow = true,
                    }
                }
            }
        }

        let (input, cache_read, cache_write, output, reasoning, reasoning_ms, total, fresh, non_reasoning_output) =
            if !saw_usage || call_conflict || agg_overflow {
                (None, None, None, None, None, None, None, None, None)
            } else {
                let total = match (input_sum, output_sum) {
                    (Some(i), Some(o)) => i.checked_add(o),
                    _ => None,
                };
                let fresh = match (input_sum, cache_read_sum, output_sum) {
                    (Some(i), Some(cr), Some(o)) => i.checked_sub(cr).and_then(|u| u.checked_add(o)),
                    _ => None,
                };
                let non_reasoning_output = match (output_sum, reasoning_sum) {
                    (Some(o), Some(r)) => o.checked_sub(r),
                    _ => None,
                };
                (
                    input_sum,
                    cache_read_sum,
                    cache_write_sum,
                    output_sum,
                    reasoning_sum,
                    reasoning_ms_sum,
                    total,
                    fresh,
                    non_reasoning_output,
                )
            };

        let mut validation = self.validation.clone();
        validation.coverage_complete = validation.rejected == 0
            && validation.held == 0
            && validation.conflicting == 0
            && validation.unsupported == 0
            && !self.gap_seen
            && !call_conflict
            && !agg_overflow;

        let unique_calls = u64::try_from(call_keys.len()).unwrap_or(u64::MAX);
        let final_effort = if served_effort_conflict {
            None
        } else {
            served_effort
        };
        let final_verdict = if verdict_conflict {
            None
        } else {
            verdict.map(|v| v.as_str().to_owned())
        };

        Summary {
            fixture: None,
            frames: validation.frames,
            unique_events,
            duplicates: validation.duplicates,
            amendments: validation.amendments,
            unique_calls,
            input,
            cache_read,
            cache_write,
            output,
            total,
            fresh,
            reasoning,
            non_reasoning_output,
            reasoning_ms,
            served_effort: final_effort,
            task_elapsed_ms,
            verdict: final_verdict,
            check_pass_count,
            eligible_for_live_selection: false,
            validation,
        }
    }

    #[must_use]
    pub fn validate_report(&self) -> FrameValidation {
        self.summarize().validation
    }

    fn try_handle_method_or_meta(&mut self, root: &Value) -> bool {
        if let Some(kind) = root.get("kind").and_then(Value::as_str)
            && matches!(kind, "coverage" | "gap" | "version")
        {
            self.handle_meta(kind);
            return true;
        }
        if let Some(method) = root.get("method").and_then(Value::as_str) {
            if method == "gap" {
                self.gap_seen = true;
                self.validation.accepted = self.validation.accepted.saturating_add(1);
                self.push_reason("stream_gap");
                return true;
            }
            if method != "event" {
                self.validation.unsupported = self.validation.unsupported.saturating_add(1);
                self.push_reason("unsupported_method");
                return true;
            }
        }
        false
    }

    fn handle_meta(&mut self, kind: &str) {
        if kind == "gap" {
            self.gap_seen = true;
            self.push_reason("gap_record");
        }
        self.validation.accepted = self.validation.accepted.saturating_add(1);
    }

    fn push_reason(&mut self, reason: &str) {
        if self.validation.reasons.len() < MAX_REASONS
            && !self.validation.reasons.iter().any(|r| r == reason)
        {
            self.validation.reasons.push(reason.to_owned());
        }
    }
}

struct Envelope<'a> {
    scope: &'a str,
    grant_epoch: u64,
    topic: &'a str,
    op: &'a str,
    event_id: Option<&'a str>,
    revision: Option<u64>,
    task_id: Option<&'a str>,
    payload: &'a Value,
}

fn extract_envelope(root: &Value) -> Option<Envelope<'_>> {
    let params = match root.get("method").and_then(Value::as_str) {
        Some("event") => root.get("params")?,
        Some(_) => return None,
        None => root,
    };
    let topic = params.get("topic").and_then(Value::as_str)?;
    let outer = match params.get("record") {
        Some(v) if v.is_object() => v,
        Some(_) => return None,
        None => params,
    };
    let payload = match outer.get("record") {
        Some(inner) if inner.is_object() => inner,
        Some(_) => return None,
        None => outer,
    };
    let scope = params
        .get("board_id")
        .and_then(Value::as_str)
        .or_else(|| outer.get("scope").and_then(Value::as_str))
        .unwrap_or("default");
    let grant_epoch = params
        .get("grant_epoch")
        .and_then(Value::as_u64)
        .or_else(|| outer.get("grant_epoch").and_then(Value::as_u64))
        .unwrap_or(0);
    let op = params
        .get("op")
        .and_then(Value::as_str)
        .or_else(|| outer.get("op").and_then(Value::as_str))
        .unwrap_or("upsert");
    let event_id = outer
        .get("event_id")
        .and_then(Value::as_str)
        .or_else(|| payload.get("event_id").and_then(Value::as_str));
    let revision = params
        .get("revision")
        .and_then(Value::as_u64)
        .or_else(|| outer.get("revision").and_then(Value::as_u64))
        .or_else(|| payload.get("revision").and_then(Value::as_u64));
    let task_id = outer
        .get("task_id")
        .and_then(Value::as_str)
        .or_else(|| payload.get("task_id").and_then(Value::as_str));

    Some(Envelope {
        scope,
        grant_epoch,
        topic,
        op,
        event_id,
        revision,
        task_id,
        payload,
    })
}

fn parse_payload(
    topic: Topic,
    op: &str,
    key: &EventKey,
    task_id: Option<&str>,
    payload: &Value,
) -> Result<StoredPayload, &'static str> {
    if op == "delete" {
        return Ok(StoredPayload::Deleted);
    }
    match topic {
        Topic::Lifecycle => {
            let state_val = payload.get("state").ok_or("missing_state")?;
            let _state: TaskState =
                serde_json::from_value(state_val.clone()).map_err(|_| "invalid_state")?;
            let elapsed_ms = match payload.get("elapsed_ms") {
                None | Some(Value::Null) => None,
                Some(v) => {
                    let ms = v.as_u64().ok_or("invalid_elapsed_ms")?;
                    if ms > MAX_COUNT {
                        return Err("counter_out_of_range");
                    }
                    Some(ms)
                }
            };
            Ok(StoredPayload::Lifecycle { elapsed_ms })
        }
        Topic::Shape => {
            if let Some(role_val) = payload.get("role")
                && !role_val.is_null()
            {
                let _role: Role =
                    serde_json::from_value(role_val.clone()).map_err(|_| "invalid_role")?;
            }
            for field in ["complexity", "difficulty"] {
                if let Some(val) = payload.get(field)
                    && !val.is_null()
                {
                    let score = val.as_u64().ok_or("invalid_shape_score")?;
                    if !(1..=5).contains(&score) {
                        return Err("invalid_shape_score");
                    }
                }
            }
            Ok(StoredPayload::Shape)
        }
        Topic::Model => {
            if let Some(eff_val) = payload.get("requested_effort")
                && !eff_val.is_null()
            {
                let _effort: Effort =
                    serde_json::from_value(eff_val.clone()).map_err(|_| "invalid_effort")?;
            }
            let served_effort = match payload.get("served_effort") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_str().ok_or("invalid_served_effort")?.to_owned()),
            };
            Ok(StoredPayload::Model { served_effort })
        }
        Topic::Usage => {
            let input = parse_metric_opt(payload, "input")?;
            let cache_read = parse_metric_opt(payload, "cache_read")?;
            let cache_write = parse_metric_opt(payload, "cache_write")?;
            let output = parse_metric_opt(payload, "output")?;
            let reasoning = parse_metric_opt(payload, "reasoning")?;
            let reasoning_ms = parse_metric_opt(payload, "reasoning_ms")?;

            if let (Some(i), Some(cr), Some(cw), Some(o), Some(r)) =
                (input, cache_read, cache_write, output, reasoning)
            {
                check_usage_math(i, cr, cw, o, r).map_err(|e| match e {
                    CoreError::Malformed(msg) if msg == "input_lt_cache_read" => {
                        "input_lt_cache_read"
                    }
                    CoreError::Malformed(msg) if msg == "output_lt_reasoning" => {
                        "output_lt_reasoning"
                    }
                    _ => "usage_arithmetic_invalid",
                })?;
            } else {
                if let (Some(i), Some(cr)) = (input, cache_read)
                    && i < cr
                {
                    return Err("input_lt_cache_read");
                }
                if let (Some(o), Some(r)) = (output, reasoning)
                    && o < r
                {
                    return Err("output_lt_reasoning");
                }
            }

            let call_key = match (
                task_id,
                payload.get("run_id").and_then(Value::as_str),
                payload.get("call_id").and_then(Value::as_str),
            ) {
                (Some(t), Some(r), Some(c)) if !t.is_empty() && !r.is_empty() && !c.is_empty() => {
                    Some(CallKey {
                        scope: key.scope.clone(),
                        grant_epoch: key.grant_epoch,
                        task_id: t.to_owned(),
                        run_id: r.to_owned(),
                        call_id: c.to_owned(),
                    })
                }
                _ => None,
            };

            Ok(StoredPayload::Usage(UsageRecord {
                call_key,
                input,
                cache_read,
                cache_write,
                output,
                reasoning,
                reasoning_ms,
            }))
        }
        Topic::Outcome => {
            let verdict_val = payload.get("verdict").ok_or("missing_verdict")?;
            let verdict: Verdict =
                serde_json::from_value(verdict_val.clone()).map_err(|_| "invalid_verdict")?;
            let check_pass_count = match payload.get("check_pass_count") {
                None | Some(Value::Null) => 0,
                Some(v) => {
                    let count = v.as_u64().ok_or("invalid_check_pass_count")?;
                    if count > MAX_COUNT {
                        return Err("counter_out_of_range");
                    }
                    count
                }
            };
            if let Some(fail_val) = payload.get("check_fail_count")
                && !fail_val.is_null()
            {
                let count = fail_val.as_u64().ok_or("invalid_check_fail_count")?;
                if count > MAX_COUNT {
                    return Err("counter_out_of_range");
                }
            }
            if let Some(corr_val) = payload.get("correction_count")
                && !corr_val.is_null()
            {
                let count = corr_val.as_u64().ok_or("invalid_correction_count")?;
                if count > MAX_COUNT {
                    return Err("counter_out_of_range");
                }
            }
            if let Some(ic_val) = payload.get("interruption_class")
                && !ic_val.is_null()
            {
                let _ic: InterruptionClass = serde_json::from_value(ic_val.clone())
                    .map_err(|_| "invalid_interruption_class")?;
            }
            if let Some(ek_val) = payload.get("evidence_kind")
                && !ek_val.is_null()
            {
                let _ek: EvidenceKind =
                    serde_json::from_value(ek_val.clone()).map_err(|_| "invalid_evidence_kind")?;
            }
            Ok(StoredPayload::Outcome {
                verdict,
                check_pass_count,
            })
        }
    }
}

fn parse_metric_opt(payload: &Value, field: &str) -> Result<Option<u64>, &'static str> {
    let Some(val) = payload.get(field) else {
        return Ok(None);
    };
    if val.is_null() {
        return Ok(None);
    }
    let metric: Metric = serde_json::from_value(val.clone()).map_err(|_| "invalid_metric")?;
    if let Some(n) = metric.value
        && n > MAX_COUNT
    {
        return Err("counter_out_of_range");
    }
    Ok(metric.value)
}

fn accumulate_opt(current: Option<u64>, next: Option<u64>, overflow: &mut bool) -> Option<u64> {
    match (current, next) {
        (Some(acc), Some(v)) => match acc.checked_add(v) {
            Some(sum) => Some(sum),
            None => {
                *overflow = true;
                None
            }
        },
        _ => None,
    }
}

fn hash_canonical(
    topic: Topic,
    op: &str,
    revision: u64,
    task_id: Option<&str>,
    payload: &Value,
) -> [u8; 32] {
    let canonical = json!({
        "topic": topic.canonical_str(),
        "op": op,
        "revision": revision,
        "task_id": task_id,
        "payload": payload,
    });
    let bytes = serde_json::to_vec(&canonical).unwrap_or_default();
    let digest = Sha256::digest(bytes);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn token_conservation_and_checked_math() {
        let input: u64 = kani::any();
        let cache_read: u64 = kani::any();
        let cache_write: u64 = kani::any();
        let output: u64 = kani::any();
        let reasoning: u64 = kani::any();

        match check_usage_math(input, cache_read, cache_write, output, reasoning) {
            Ok(c) => {
                assert!(c.input <= MAX_COUNT);
                assert!(c.output <= MAX_COUNT);
                assert!(c.input >= c.cache_read);
                assert!(c.output >= c.reasoning);
                assert_eq!(c.total, c.input + c.output);
                assert_eq!(c.fresh + c.cache_read, c.total);
                assert_eq!(c.non_reasoning_output + c.reasoning, c.output);
            }
            Err(_) => {
                let valid_range = input <= MAX_COUNT
                    && cache_read <= MAX_COUNT
                    && cache_write <= MAX_COUNT
                    && output <= MAX_COUNT
                    && reasoning <= MAX_COUNT;
                let valid_order = input >= cache_read && output >= reasoning;
                assert!(!valid_range || !valid_order);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVENTS_FIXTURE: &str = include_str!("../../../specs/fixtures/events.jsonl");
    const EXPECTED_FIXTURE: &str = include_str!("../../../specs/fixtures/expected.json");

    #[test]
    fn fixture_events_match_expected_json() -> Result<(), Box<dyn std::error::Error>> {
        let expected: Value = serde_json::from_str(EXPECTED_FIXTURE)?;
        let mut ledger = Ledger::new();
        ledger.ingest_bytes(EVENTS_FIXTURE.as_bytes());
        let summary = ledger.summarize();

        assert_eq!(Some(summary.frames), expected["frames"].as_u64());
        assert_eq!(Some(summary.unique_events), expected["unique_events"].as_u64());
        assert_eq!(Some(summary.duplicates), expected["duplicates"].as_u64());
        assert_eq!(Some(summary.amendments), expected["amendments"].as_u64());
        assert_eq!(Some(summary.unique_calls), expected["unique_calls"].as_u64());
        assert_eq!(summary.input, expected["input"].as_u64());
        assert_eq!(summary.cache_read, expected["cache_read"].as_u64());
        assert_eq!(summary.cache_write, expected["cache_write"].as_u64());
        assert_eq!(summary.output, expected["output"].as_u64());
        assert_eq!(summary.total, expected["total"].as_u64());
        assert_eq!(summary.fresh, expected["fresh"].as_u64());
        assert_eq!(summary.reasoning, expected["reasoning"].as_u64());
        assert_eq!(
            summary.non_reasoning_output,
            expected["non_reasoning_output"].as_u64()
        );
        assert_eq!(summary.reasoning_ms, expected["reasoning_ms"].as_u64());
        assert_eq!(
            summary.served_effort.as_deref(),
            expected["served_effort"].as_str()
        );
        assert_eq!(
            summary.task_elapsed_ms,
            expected["task_elapsed_ms"].as_u64()
        );
        assert_eq!(summary.verdict.as_deref(), expected["verdict"].as_str());
        assert_eq!(
            Some(summary.check_pass_count),
            expected["check_pass_count"].as_u64()
        );
        assert_eq!(
            Some(summary.eligible_for_live_selection),
            expected["eligible_for_live_selection"].as_bool()
        );
        assert!(summary.validation.coverage_complete);
        assert_eq!(summary.validation.rejected, 0);
        assert_eq!(summary.validation.held, 0);
        assert_eq!(summary.validation.conflicting, 0);
        assert_eq!(summary.validation.unsupported, 0);
        Ok(())
    }

    #[test]
    fn conflicting_revision_quarantines_and_tombstone_removes() {
        let mut ledger = Ledger::new();
        ledger.ingest_line(br#"{"topic":"telemetry.lifecycle","task_id":"t1","event_id":"e1","revision":1,"state":"running","elapsed_ms":10}"#);
        ledger.ingest_line(br#"{"topic":"telemetry.lifecycle","task_id":"t1","event_id":"e1","revision":1,"state":"done","elapsed_ms":20}"#);
        let report = ledger.validate_report();
        assert_eq!(report.conflicting, 1);
        assert!(!report.coverage_complete);

        let mut tomb = Ledger::new();
        tomb.ingest_line(br#"{"topic":"telemetry.outcome","task_id":"t1","event_id":"e2","revision":1,"verdict":"pass","check_pass_count":2}"#);
        assert_eq!(tomb.summarize().check_pass_count, 2);
        tomb.ingest_line(br#"{"topic":"telemetry.outcome","op":"delete","task_id":"t1","event_id":"e2","revision":2}"#);
        let after = tomb.summarize();
        assert_eq!(after.unique_events, 0);
        assert_eq!(after.check_pass_count, 0);
        assert_eq!(after.verdict, None);
        assert!(after.validation.coverage_complete);
    }

    #[test]
    fn missing_newline_and_v2_nested_wrapper_handled() {
        let mut ledger = Ledger::new();
        ledger.ingest_bytes(br#"{"topic":"telemetry.lifecycle","task_id":"t1","event_id":"e1","revision":1,"record":{"state":"done","elapsed_ms":500}}"#);
        let summary = ledger.summarize();
        assert_eq!(summary.validation.rejected, 1);
        assert!(!summary.validation.coverage_complete);

        let mut v2 = Ledger::new();
        v2.ingest_bytes(b"{\"method\":\"event\",\"params\":{\"board_id\":\"b1\",\"grant_epoch\":2,\"topic\":\"telemetry.lifecycle\",\"op\":\"upsert\",\"revision\":1,\"record\":{\"task_id\":\"t1\",\"event_id\":\"e1\",\"revision\":1,\"record\":{\"state\":\"done\",\"elapsed_ms\":500}}}}\n");
        let s2 = v2.summarize();
        assert_eq!(s2.unique_events, 1);
        assert_eq!(s2.task_elapsed_ms, Some(500));
        assert!(s2.validation.coverage_complete);
    }
}

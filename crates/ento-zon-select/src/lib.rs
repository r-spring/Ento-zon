use ento_zon_core::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RubricInput {
    pub method_uncertainty: Option<u8>,
    pub inference_depth: Option<u8>,
    pub evidence_conflict: Option<u8>,
    pub verification_difficulty: Option<u8>,
    pub complexity: Option<u8>,
    pub acceptance_defined: Option<bool>,
    pub deterministic_available: Option<bool>,
    pub family: Option<String>,
    pub operation: Option<String>,
    pub role: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RubricResult {
    pub difficulty_min: u8,
    pub difficulty_max: u8,
    pub complexity: u8,
    pub ambiguous: bool,
    pub deterministic_preferred: bool,
    pub rubric_version: String,
    pub reasons: Vec<String>,
}

#[must_use]
pub fn difficulty_from_sum(sum: u8) -> u8 {
    (1 + (sum.saturating_add(1) / 2)).min(5)
}

#[must_use]
pub fn rubric_difficulty_bounds(dims: [Option<u8>; 4]) -> Option<(u8, u8)> {
    let mut sum_min = 0u8;
    let mut sum_max = 0u8;
    for dim in dims {
        match dim {
            Some(v) if v <= 2 => {
                sum_min = sum_min.saturating_add(v);
                sum_max = sum_max.saturating_add(v);
            }
            Some(_) => return None,
            None => {
                sum_max = sum_max.saturating_add(2);
            }
        }
    }
    Some((difficulty_from_sum(sum_min), difficulty_from_sum(sum_max)))
}

#[must_use]
pub fn candidate_qualifies(
    quality_lower_bps: u32,
    quality_floor_bps: u32,
    quality_diff_lower_bps: i64,
    noninferiority_margin_bps: u32,
    savings_lower_bps: i64,
    minimum_savings_bps: u32,
) -> bool {
    quality_lower_bps >= quality_floor_bps
        && quality_diff_lower_bps >= -i64::from(noninferiority_margin_bps)
        && savings_lower_bps >= i64::from(minimum_savings_bps)
}

pub fn classify_rubric(input: &RubricInput) -> Result<RubricResult, CoreError> {
    let named = [
        ("method_uncertainty", input.method_uncertainty),
        ("inference_depth", input.inference_depth),
        ("evidence_conflict", input.evidence_conflict),
        ("verification_difficulty", input.verification_difficulty),
    ];
    let mut reasons = Vec::new();
    for (name, val) in named {
        match val {
            Some(v) if v > 2 => {
                return Err(CoreError::Malformed(format!(
                    "{name} must be 0, 1, or 2, got {v}"
                )));
            }
            None => reasons.push(format!("{name}_unknown")),
            Some(_) => {}
        }
    }
    let dims = [
        input.method_uncertainty,
        input.inference_depth,
        input.evidence_conflict,
        input.verification_difficulty,
    ];
    let (difficulty_min, difficulty_max) = rubric_difficulty_bounds(dims)
        .ok_or_else(|| CoreError::Malformed("rubric dimension out of range 0..=2".to_owned()))?;

    let complexity = match input.complexity {
        Some(c) if (1..=5).contains(&c) => c,
        Some(c) => {
            return Err(CoreError::Malformed(format!(
                "complexity must be 1..=5, got {c}"
            )));
        }
        None => {
            reasons.push("complexity_unknown".to_owned());
            1
        }
    };

    let scope_ambiguous = input.acceptance_defined == Some(false);
    if scope_ambiguous {
        reasons.push("ambiguous_scope".to_owned());
    }
    let spans_boundary = difficulty_min != difficulty_max;
    if spans_boundary {
        reasons.push("difficulty_range_spans_boundary".to_owned());
    }
    let ambiguous = scope_ambiguous || spans_boundary;

    let deterministic_preferred =
        input.deterministic_available == Some(true) && difficulty_max == 1;
    if deterministic_preferred {
        reasons.push("deterministic_preferred".to_owned());
    }

    reasons.sort_unstable();
    reasons.dedup();

    Ok(RubricResult {
        difficulty_min,
        difficulty_max,
        complexity,
        ambiguous,
        deterministic_preferred,
        rubric_version: "rubric-v1".to_owned(),
        reasons,
    })
}

fn parse_opt_dim(val: Option<&Value>, label: &str) -> Result<Option<u8>, CoreError> {
    match val {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| CoreError::Malformed(format!("{label} must be 0, 1, or 2")))?;
            let b = u8::try_from(n)
                .map_err(|_| CoreError::Malformed(format!("{label} must be 0, 1, or 2")))?;
            if b > 2 {
                return Err(CoreError::Malformed(format!(
                    "{label} must be 0, 1, or 2, got {b}"
                )));
            }
            Ok(Some(b))
        }
    }
}

fn parse_opt_u8(val: Option<&Value>, label: &str) -> Result<Option<u8>, CoreError> {
    match val {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| CoreError::Malformed(format!("{label} must be a small integer")))?;
            u8::try_from(n)
                .map(Some)
                .map_err(|_| CoreError::Malformed(format!("{label} out of range")))
        }
    }
}

fn parse_opt_bool(val: Option<&Value>, label: &str) -> Result<Option<bool>, CoreError> {
    match val {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or_else(|| CoreError::Malformed(format!("{label} must be a boolean"))),
    }
}

fn parse_opt_str(val: Option<&Value>, label: &str) -> Result<Option<String>, CoreError> {
    match val {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .map(|s| Some(s.to_owned()))
            .ok_or_else(|| CoreError::Malformed(format!("{label} must be a string"))),
    }
}

fn parse_rubric_input(input: &Value) -> Result<RubricInput, CoreError> {
    let obj = input
        .as_object()
        .ok_or_else(|| CoreError::Malformed("rubric input must be a JSON object".to_owned()))?;
    let mut scores = [None, None, None, None];
    if let Some(arr_val) = obj.get("scores") {
        let arr = arr_val
            .as_array()
            .ok_or_else(|| CoreError::Malformed("scores must be an array of 4 values".to_owned()))?;
        if arr.len() != 4 {
            return Err(CoreError::Malformed(
                "scores must have exactly 4 elements".to_owned(),
            ));
        }
        for (idx, slot) in scores.iter_mut().enumerate() {
            *slot = parse_opt_dim(arr.get(idx), "scores entry")?;
        }
    }
    let pick_dim = |key: &str, idx: usize| -> Result<Option<u8>, CoreError> {
        if obj.contains_key(key) {
            parse_opt_dim(obj.get(key), key)
        } else {
            Ok(scores[idx])
        }
    };
    Ok(RubricInput {
        method_uncertainty: pick_dim("method_uncertainty", 0)?,
        inference_depth: pick_dim("inference_depth", 1)?,
        evidence_conflict: pick_dim("evidence_conflict", 2)?,
        verification_difficulty: pick_dim("verification_difficulty", 3)?,
        complexity: parse_opt_u8(obj.get("complexity"), "complexity")?,
        acceptance_defined: parse_opt_bool(obj.get("acceptance_defined"), "acceptance_defined")?,
        deterministic_available: parse_opt_bool(
            obj.get("deterministic_available"),
            "deterministic_available",
        )?,
        family: parse_opt_str(obj.get("family"), "family")?,
        operation: parse_opt_str(obj.get("operation"), "operation")?,
        role: parse_opt_str(obj.get("role"), "role")?,
    })
}

pub fn classify_json(input: &Value) -> Result<Value, CoreError> {
    let parsed = parse_rubric_input(input)?;
    let res = classify_rubric(&parsed)?;
    serde_json::to_value(res).map_err(|err| CoreError::Malformed(err.to_string()))
}

struct PolicyThresholds {
    version: String,
    quality_floor_bps: u32,
    noninferiority_margin_bps: u32,
    minimum_savings_bps: u32,
}

fn parse_policy(policy: &Value) -> Result<Option<PolicyThresholds>, CoreError> {
    let Some(obj) = policy.as_object() else {
        return Ok(None);
    };
    let req_bps = |key: &str| -> Result<Option<u32>, CoreError> {
        match obj.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => {
                let n = v
                    .as_u64()
                    .ok_or_else(|| CoreError::Malformed(format!("{key} must be integer bps")))?;
                let b = u32::try_from(n)
                    .map_err(|_| CoreError::Malformed(format!("{key} out of range")))?;
                if b > 10_000 {
                    return Err(CoreError::Malformed(format!("{key} exceeds 10000 bps")));
                }
                Ok(Some(b))
            }
        }
    };
    let qf = req_bps("quality_floor_bps")?;
    let nm = req_bps("noninferiority_margin_bps")?;
    let ms = req_bps("minimum_savings_bps")?;
    let version = parse_opt_str(obj.get("version").or_else(|| obj.get("policy")), "policy")?
        .unwrap_or_else(|| "selection-policy-v1".to_owned());
    match (qf, nm, ms) {
        (Some(quality_floor_bps), Some(noninferiority_margin_bps), Some(minimum_savings_bps)) => {
            Ok(Some(PolicyThresholds {
                version,
                quality_floor_bps,
                noninferiority_margin_bps,
                minimum_savings_bps,
            }))
        }
        _ => Ok(None),
    }
}

fn eligibility_passes(val: Option<&Value>) -> bool {
    match val {
        Some(Value::String(s)) => s == "pass",
        Some(Value::Object(obj)) => {
            obj.get("status").and_then(Value::as_str) == Some("pass")
                && obj
                    .get("eligible_for_live_selection")
                    .and_then(Value::as_bool)
                    != Some(false)
        }
        _ => false,
    }
}

fn lookup<'a>(primary: &'a Value, secondary: &'a Value, key: &str) -> Option<&'a Value> {
    primary.get(key).or_else(|| secondary.get(key))
}

struct Arm {
    id: String,
    quality_lower_bps: u32,
    cost_units: u64,
    permission_allowed: bool,
    q_diff_lower_bps: Option<i64>,
    savings_lower_bps: Option<i64>,
}

fn parse_arms(val: Option<&Value>) -> Result<Vec<Arm>, CoreError> {
    let Some(arr_val) = val else {
        return Ok(Vec::new());
    };
    let arr = arr_val
        .as_array()
        .ok_or_else(|| CoreError::Malformed("arms must be an array".to_owned()))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item
            .as_object()
            .ok_or_else(|| CoreError::Malformed("each arm must be an object".to_owned()))?;
        let id = parse_opt_str(obj.get("id"), "arm.id")?
            .ok_or_else(|| CoreError::Malformed("arm.id is required".to_owned()))?;
        let q_raw = obj
            .get("quality_lower_bps")
            .and_then(Value::as_u64)
            .ok_or_else(|| {
                CoreError::Malformed("arm.quality_lower_bps must be integer bps".to_owned())
            })?;
        let quality_lower_bps = u32::try_from(q_raw)
            .ok()
            .filter(|&b| b <= 10_000)
            .ok_or_else(|| CoreError::Malformed("arm.quality_lower_bps out of range".to_owned()))?;
        let cost_units = obj
            .get("cost_units")
            .and_then(Value::as_u64)
            .ok_or_else(|| CoreError::Malformed("arm.cost_units must be integer".to_owned()))?;
        let permission_allowed =
            parse_opt_bool(obj.get("permission_allowed"), "arm.permission_allowed")?
                .unwrap_or(true);
        let q_diff_lower_bps = obj
            .get("quality_difference_lower_bps")
            .and_then(Value::as_i64);
        let savings_lower_bps = obj.get("savings_lower_bps").and_then(Value::as_i64);
        out.push(Arm {
            id,
            quality_lower_bps,
            cost_units,
            permission_allowed,
            q_diff_lower_bps,
            savings_lower_bps,
        });
    }
    Ok(out)
}

fn paired_evidence(
    cand: &Arm,
    incumbent_id: &str,
    evidence: &Value,
    profile: &Value,
) -> Option<(i64, i64)> {
    if let (Some(qd), Some(sv)) = (cand.q_diff_lower_bps, cand.savings_lower_bps) {
        return Some((qd, sv));
    }
    let key = format!(
        "{}_vs_{}",
        cand.id.to_ascii_lowercase(),
        incumbent_id.to_ascii_lowercase()
    );
    let pair = evidence
        .get("comparisons")
        .and_then(|c| c.get(&key))
        .or_else(|| profile.get("comparisons").and_then(|c| c.get(&key)))
        .or_else(|| evidence.get(&key))
        .or_else(|| profile.get(&key))?;
    let qd = pair.get("quality_difference_lower_bps")?.as_i64()?;
    let sv = pair.get("savings_lower_bps")?.as_i64()?;
    Some((qd, sv))
}

#[allow(clippy::too_many_arguments)]
fn build_decision(
    kind: &str,
    status: &str,
    recommended: Option<&str>,
    policy_version: &str,
    eligible_options: Vec<String>,
    excluded_reasons: Vec<Value>,
    mut reasons: Vec<String>,
    override_flag: bool,
    rubric: Option<&RubricResult>,
    evidence: &Value,
    profile: &Value,
) -> Value {
    reasons.sort_unstable();
    reasons.dedup();
    json!({
        "kind": kind,
        "status": status,
        "recommended": recommended,
        "profile_version": "rubric-v1",
        "policy_version": policy_version,
        "eligible_options": eligible_options,
        "excluded_reasons": excluded_reasons,
        "reasons": reasons,
        "override": override_flag,
        "rubric": rubric,
        "sample_count": lookup(evidence, profile, "sample_count").cloned().unwrap_or(Value::Null),
        "evidence_window": lookup(evidence, profile, "evidence_window")
            .cloned()
            .unwrap_or(Value::Null),
        "missingness": lookup(evidence, profile, "missingness").cloned().unwrap_or(Value::Null),
        "expiry": lookup(evidence, profile, "expiry").cloned().unwrap_or(Value::Null),
        "units": lookup(evidence, profile, "units").cloned().unwrap_or(Value::Null),
    })
}

fn evaluate_single(
    profile: &Value,
    evidence: &Value,
    policy: &Value,
) -> Result<Value, CoreError> {
    if !profile.is_object() {
        return Err(CoreError::Malformed(
            "profile must be a JSON object".to_owned(),
        ));
    }
    let kind = parse_opt_str(lookup(profile, evidence, "kind"), "kind")?
        .unwrap_or_else(|| "unknown".to_owned());
    let policy_parsed = parse_policy(policy)?;
    let policy_version = policy_parsed
        .as_ref()
        .map_or("selection-policy-v1", |p| p.version.as_str());

    let rubric_present = [
        "scores",
        "method_uncertainty",
        "inference_depth",
        "evidence_conflict",
        "verification_difficulty",
    ]
    .iter()
    .any(|k| profile.get(*k).is_some());
    let rubric = if rubric_present {
        Some(classify_rubric(&parse_rubric_input(profile)?)?)
    } else {
        None
    };

    let acceptance_defined = parse_opt_bool(
        lookup(profile, evidence, "acceptance_defined"),
        "acceptance_defined",
    )?;
    if acceptance_defined == Some(false) {
        return Ok(build_decision(
            &kind,
            "clarify",
            None,
            policy_version,
            Vec::new(),
            Vec::new(),
            vec!["ambiguous_scope".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    }

    if !eligibility_passes(lookup(evidence, profile, "eligibility")) {
        return Ok(build_decision(
            &kind,
            "abstain",
            None,
            policy_version,
            Vec::new(),
            Vec::new(),
            vec!["unavailable".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    }

    if parse_opt_bool(
        lookup(evidence, profile, "evidence_current"),
        "evidence_current",
    )? == Some(false)
    {
        return Ok(build_decision(
            &kind,
            "abstain",
            None,
            policy_version,
            Vec::new(),
            Vec::new(),
            vec!["stale".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    }

    if parse_opt_bool(lookup(evidence, profile, "overlap"), "overlap")? == Some(false) {
        return Ok(build_decision(
            &kind,
            "abstain",
            None,
            policy_version,
            Vec::new(),
            Vec::new(),
            vec!["no_overlap".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    }

    let deterministic_available = parse_opt_bool(
        lookup(profile, evidence, "deterministic_available"),
        "deterministic_available",
    )?;
    if deterministic_available == Some(true)
        && rubric.as_ref().is_some_and(|r| r.difficulty_max == 1)
    {
        return Ok(build_decision(
            &kind,
            "deterministic",
            None,
            policy_version,
            Vec::new(),
            Vec::new(),
            vec!["deterministic_preferred".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    }

    if let Some(preferred) =
        parse_opt_str(lookup(profile, evidence, "preferred"), "preferred")?
            .filter(|s| !s.is_empty())
    {
        return Ok(build_decision(
            &kind,
            "retain",
            Some(&preferred),
            policy_version,
            vec![preferred.clone()],
            Vec::new(),
            vec!["user_override".to_owned()],
            true,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    }

    let Some(thresholds) = policy_parsed else {
        return Ok(build_decision(
            &kind,
            "abstain",
            None,
            policy_version,
            Vec::new(),
            Vec::new(),
            vec!["unavailable".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    };

    let incumbent_id = parse_opt_str(lookup(evidence, profile, "incumbent"), "incumbent")?;
    let arms = parse_arms(lookup(evidence, profile, "arms"))?;
    let mut eligible_options = Vec::new();
    let mut excluded_reasons = Vec::new();
    let mut qualified_arms = Vec::new();

    for arm in &arms {
        if !arm.permission_allowed {
            excluded_reasons.push(json!({ "id": arm.id, "reason": "permission" }));
        } else if arm.quality_lower_bps < thresholds.quality_floor_bps {
            excluded_reasons.push(json!({ "id": arm.id, "reason": "quality_floor" }));
        } else {
            eligible_options.push(arm.id.clone());
            qualified_arms.push(arm);
        }
    }

    let Some(inc_id) = incumbent_id.as_deref() else {
        return Ok(build_decision(
            &kind,
            "abstain",
            None,
            &thresholds.version,
            eligible_options,
            excluded_reasons,
            vec!["sparse".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    };
    let Some(inc_arm) = arms.iter().find(|a| a.id == inc_id) else {
        return Ok(build_decision(
            &kind,
            "retain",
            Some(inc_id),
            &thresholds.version,
            eligible_options,
            excluded_reasons,
            vec!["sparse".to_owned()],
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ));
    };

    let mut best: Option<(&Arm, i64)> = None;
    let mut retain_reasons = Vec::new();
    for cand in qualified_arms {
        if cand.id == inc_id || cand.cost_units >= inc_arm.cost_units {
            continue;
        }
        let Some((q_diff, savings)) = paired_evidence(cand, inc_id, evidence, profile) else {
            excluded_reasons.push(json!({ "id": cand.id, "reason": "sparse" }));
            retain_reasons.push("sparse".to_owned());
            continue;
        };
        if !candidate_qualifies(
            cand.quality_lower_bps,
            thresholds.quality_floor_bps,
            q_diff,
            thresholds.noninferiority_margin_bps,
            savings,
            thresholds.minimum_savings_bps,
        ) {
            if q_diff < -i64::from(thresholds.noninferiority_margin_bps) {
                excluded_reasons.push(json!({ "id": cand.id, "reason": "quality_uncertainty" }));
                retain_reasons.push("quality_uncertainty".to_owned());
            } else {
                excluded_reasons.push(json!({ "id": cand.id, "reason": "limited_savings" }));
                retain_reasons.push("limited_savings".to_owned());
            }
            continue;
        }
        let replace = match best {
            None => true,
            Some((prev, prev_savings)) => {
                savings > prev_savings
                    || (savings == prev_savings && cand.cost_units < prev.cost_units)
                    || (savings == prev_savings
                        && cand.cost_units == prev.cost_units
                        && cand.quality_lower_bps > prev.quality_lower_bps)
                    || (savings == prev_savings
                        && cand.cost_units == prev.cost_units
                        && cand.quality_lower_bps == prev.quality_lower_bps
                        && cand.id < prev.id)
            }
        };
        if replace {
            best = Some((cand, savings));
        }
    }

    if let Some((winner, _)) = best {
        Ok(build_decision(
            &kind,
            "recommend",
            Some(&winner.id),
            &thresholds.version,
            eligible_options,
            excluded_reasons,
            Vec::new(),
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ))
    } else {
        Ok(build_decision(
            &kind,
            "retain",
            Some(inc_id),
            &thresholds.version,
            eligible_options,
            excluded_reasons,
            retain_reasons,
            false,
            rubric.as_ref(),
            evidence,
            profile,
        ))
    }
}

fn recommend_batch(
    batch: &Map<String, Value>,
    fallback_policy: &Value,
) -> Result<Value, CoreError> {
    let base = batch
        .get("base")
        .and_then(Value::as_object)
        .ok_or_else(|| CoreError::Malformed("batch base must be an object".to_owned()))?;
    let cases = batch
        .get("cases")
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::Malformed("batch cases must be an array".to_owned()))?;
    let kind = batch
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let batch_policy = batch.get("policy").unwrap_or(fallback_policy);

    let mut results = Vec::with_capacity(cases.len());
    for entry in cases {
        let arr = entry
            .as_array()
            .ok_or_else(|| CoreError::Malformed("each case must be an array".to_owned()))?;
        if arr.len() < 2 {
            return Err(CoreError::Malformed(
                "each case must contain at least [name, overrides]".to_owned(),
            ));
        }
        let case_name = arr[0]
            .as_str()
            .ok_or_else(|| CoreError::Malformed("case name must be a string".to_owned()))?;
        let overrides = arr[1]
            .as_object()
            .ok_or_else(|| CoreError::Malformed("case overrides must be an object".to_owned()))?;

        let mut merged = base.clone();
        merged.entry("kind".to_owned()).or_insert_with(|| json!(kind));
        for (k, v) in overrides {
            merged.insert(k.clone(), v.clone());
        }
        let merged_val = Value::Object(merged);
        let mut out = evaluate_single(&merged_val, &merged_val, batch_policy)?;
        if let Some(obj) = out.as_object_mut() {
            obj.insert("case".to_owned(), json!(case_name));
            if let Some(exp_status) = arr.get(2) {
                obj.insert("expected_status".to_owned(), exp_status.clone());
            }
            if let Some(exp_sel) = arr.get(3) {
                obj.insert("expected_recommended".to_owned(), exp_sel.clone());
            }
        }
        results.push(out);
    }

    Ok(json!({
        "kind": kind,
        "results": results,
    }))
}

pub fn recommend_json(
    profile: &Value,
    evidence: &Value,
    policy: &Value,
) -> Result<Value, CoreError> {
    if let Some(obj) = profile.as_object()
        && obj.contains_key("cases")
        && obj.contains_key("base")
        && obj.contains_key("policy")
    {
        return recommend_batch(obj, policy);
    }
    evaluate_single(profile, evidence, policy)
}

#[cfg(kani)]
mod proofs {
    use super::{candidate_qualifies, difficulty_from_sum, rubric_difficulty_bounds};

    #[kani::proof]
    fn rubric_bounds_and_monotonic() {
        let decode = |raw: u8| -> Option<u8> {
            match raw {
                0..=2 => Some(raw),
                _ => None,
            }
        };
        let d0 = decode(kani::any());
        let d1 = decode(kani::any());
        let d2 = decode(kani::any());
        let d3 = decode(kani::any());
        let bounds = rubric_difficulty_bounds([d0, d1, d2, d3]);
        if let Some((lo, hi)) = bounds {
            kani::assert((1..=5).contains(&lo), "difficulty_min in 1..=5");
            kani::assert((1..=5).contains(&hi), "difficulty_max in 1..=5");
            kani::assert(lo <= hi, "difficulty_min <= difficulty_max");
        } else {
            kani::assert(false, "decoded dimensions are valid");
        }

        let s: u8 = kani::any();
        if s < 8 {
            kani::assert(
                difficulty_from_sum(s) <= difficulty_from_sum(s + 1),
                "difficulty is monotonic",
            );
        }
    }

    #[kani::proof]
    fn quality_floor_gate_sound() {
        let q: u32 = kani::any();
        let floor: u32 = kani::any();
        let q_diff: i64 = kani::any();
        let margin: u32 = kani::any();
        let savings: i64 = kani::any();
        let min_savings: u32 = kani::any();
        let ok = candidate_qualifies(q, floor, q_diff, margin, savings, min_savings);
        if q < floor {
            kani::assert(!ok, "below quality floor must never pass");
        }
        if q_diff < -i64::from(margin) {
            kani::assert(!ok, "below noninferiority margin must never pass");
        }
        if savings < i64::from(min_savings) {
            kani::assert(!ok, "below minimum savings must never pass");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{classify_json, recommend_json};
    use serde_json::{Value, json};

    const DECISIONS_FIXTURE: &str = include_str!("../../../specs/fixtures/decisions.json");

    fn require(cond: bool, msg: &str) -> Result<(), Box<dyn std::error::Error>> {
        if cond { Ok(()) } else { Err(msg.into()) }
    }

    #[test]
    fn all_nine_decision_fixture_cases() -> Result<(), Box<dyn std::error::Error>> {
        let fixture: Value = serde_json::from_str(DECISIONS_FIXTURE)?;
        let out = recommend_json(&fixture, &json!({}), &json!({}))?;
        let results = out["results"]
            .as_array()
            .ok_or("results must be an array")?;
        require(results.len() == 9, "expected all 9 fixture cases")?;
        for row in results {
            let name = row["case"].as_str().ok_or("case name missing")?;
            let exp_status = row["expected_status"].clone();
            let exp_rec = row["expected_recommended"].clone();
            require(
                row["status"] == exp_status,
                &format!("status mismatch for case '{name}'"),
            )?;
            require(
                row["recommended"] == exp_rec,
                &format!("recommended mismatch for case '{name}'"),
            )?;
            require(
                row["kind"] == "synthetic-only",
                &format!("synthetic marker lost for case '{name}'"),
            )?;
            if name == "locked" {
                require(row["override"] == true, "locked case must set override")?;
            }
            if name == "qualified" {
                let excluded = row["excluded_reasons"]
                    .as_array()
                    .ok_or("excluded_reasons missing")?;
                require(
                    excluded
                        .iter()
                        .any(|e| e["id"] == "A" && e["reason"] == "quality_floor"),
                    "arm A must be excluded for quality_floor",
                )?;
            }
        }
        Ok(())
    }

    #[test]
    fn rubric_v1_spec_examples() -> Result<(), Box<dyn std::error::Error>> {
        let local = classify_json(&json!({
            "family": "transformation",
            "scores": [0, 0, 0, 0],
            "complexity": 1,
            "deterministic_available": true,
            "acceptance_defined": true
        }))?;
        require(local["difficulty_min"] == 1, "local diff min == 1")?;
        require(local["difficulty_max"] == 1, "local diff max == 1")?;
        require(
            local["deterministic_preferred"] == true,
            "local prefers deterministic",
        )?;
        require(local["rubric_version"] == "rubric-v1", "rubric version")?;

        let debug = classify_json(&json!({
            "scores": [2, 2, 1, 1],
            "complexity": 3
        }))?;
        require(debug["difficulty_min"] == 4, "debug diff min == 4")?;
        require(debug["difficulty_max"] == 4, "debug diff max == 4")?;
        require(debug["ambiguous"] == false, "debug not ambiguous")?;

        let unknown = classify_json(&json!({
            "method_uncertainty": 1,
            "inference_depth": null,
            "evidence_conflict": 0,
            "verification_difficulty": 0
        }))?;
        require(unknown["difficulty_min"] == 2, "unknown min sum 1 -> d2")?;
        require(unknown["difficulty_max"] == 3, "unknown max sum 3 -> d3")?;
        require(unknown["ambiguous"] == true, "spanning range is ambiguous")?;

        let invalid = classify_json(&json!({ "scores": [3, 0, 0, 0] }));
        require(invalid.is_err(), "score > 2 must error")?;
        Ok(())
    }
}

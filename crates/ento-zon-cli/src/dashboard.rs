//! What the top-bar pill and the dashboard show. Pure: counts in, JSON out.

use ento_zon_core::{FrameValidation, Report};
use ento_zon_validate::{ValidationPolicy, reaches_bps, sensitivity_bounds_bps};
use serde_json::{Value, json};

fn share_bps(part: u64, whole: u64) -> Option<u32> {
    sensitivity_bounds_bps(part, whole.saturating_sub(part), 0).map(|(low, _)| low)
}

fn counted(n: u64, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// Everything that makes the figures less than the whole truth.
pub fn warnings(report: &Report, validation: &FrameValidation, last_error: Option<&str>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut add = |severity: &str, code: &str, detail: String| {
        out.push(json!({ "severity": severity, "code": code, "detail": detail }));
    };
    let refused = validation
        .rejected
        .saturating_add(validation.held)
        .saturating_add(validation.conflicting)
        .saturating_add(validation.unsupported);
    if refused > 0 {
        let why = validation.reasons.join(", ").replace('_', " ");
        add("halt", "Records left out", format!("{}: {why}", counted(refused, "record")));
    }
    if let Some(eligible) = report.eligible_starts
        && report.observed_starts < eligible
    {
        add("warn", "Starts not measured", format!("{} of {eligible} task starts were measured", report.observed_starts));
    }
    for (reason, n) in &report.gaps {
        add("warn", "Gap", format!("{} in the record: {}", counted(*n, "gap"), reason.replace('_', " ")));
    }
    for version in &report.unreviewed {
        add("warn", "Unchecked version", format!("nobody has compared {version} with the reader"));
    }
    if report.mixed_tasks > 0 {
        let n = counted(report.mixed_tasks, "task");
        add("warn", "Mixed models", format!("{n} used more than one model or effort, so results leave them out"));
    }
    if report.unplaced_readings > 0 {
        let n = counted(report.unplaced_readings, "reading");
        add("warn", "Model unknown", format!("{n} could not be tied to a model"));
    }
    if let Some(err) = last_error {
        add("warn", "Last error", err.to_owned());
    }
    out
}

/// The descriptor of the pill in the board's top bar.
pub fn pill(report: &Report, phase: &str, warnings: &[Value]) -> Value {
    let policy = ValidationPolicy::default();
    let (text, tone) = match share_bps(report.metered, report.readings) {
        _ if phase != "live" => (phase.to_owned(), "neutral"),
        None if warnings.is_empty() => ("no records yet".to_owned(), "neutral"),
        None => (counted(count(warnings), "warning"), "warn"),
        Some(bps) => {
            let mut text = format!("{}% measured", bps / 100);
            if !warnings.is_empty() {
                text = format!("{text} · {}", counted(count(warnings), "warning"));
            }
            let is_ok = warnings.is_empty() && bps >= policy.minimum_metering_bps;
            (text, if is_ok { "ok" } else { "warn" })
        }
    };
    let tone = if warnings.iter().any(|w| w["severity"] == "halt") { "error" } else { tone };
    let tooltip = if phase == "live" {
        format!("{} of {} usage readings have token counts. Click for the dashboard.", report.metered, report.readings)
    } else {
        "Click for the dashboard.".to_owned()
    };
    json!({
        "kind": "pill",
        "text": format!("Ento-zon · {text}"),
        "tone": tone,
        "tooltip": tooltip,
        "action": { "type": "open_panel", "panel_id": "dashboard" }
    })
}

fn count(items: &[Value]) -> u64 {
    u64::try_from(items.len()).unwrap_or(u64::MAX)
}

/// The dashboard's tables.
pub fn tables(report: &Report) -> Value {
    let policy = ValidationPolicy::default();
    let mut coverage = Vec::new();
    let mut results = Vec::new();
    let mut ranges = Vec::new();
    for (config, n) in &report.configs {
        let graded = n.accepted.saturating_add(n.failed);
        let is_metered = reaches_bps(n.metered, n.readings, policy.minimum_metering_bps);
        let is_served = reaches_bps(n.served, n.runs, policy.minimum_served_bps);
        let is_graded = reaches_bps(graded, n.tasks, policy.minimum_verdict_bps);
        coverage.push(json!({
            "provider": config.provider, "model": config.model, "effort": config.effort,
            "calls": n.readings,
            "metered_bps": share_bps(n.metered, n.readings),
            "served_bps": share_bps(n.served, n.runs),
            "verdict_bps": share_bps(graded, n.tasks),
            "status": if is_metered && is_served && is_graded { "complete" } else { "partial" },
        }));
        if n.tasks == 0 {
            continue;
        }
        let name = format!("{} {} {}", config.provider, config.model, config.effort);
        let fresh = (n.fresh_unknown == 0).then_some(n.fresh);
        let is_enough = is_metered && is_graded && n.tasks >= policy.minimum_shared_roots;
        results.push(json!({
            "cohort": name, "sample_count": n.tasks, "graded": graded, "accepted": n.accepted,
            "fresh_tokens": fresh,
            "cost_per_accepted_goal": fresh.and_then(|f| f.checked_div(n.accepted)),
            "eligibility": if is_enough { "ok" } else { "hold" },
        }));
        let ungraded = n.tasks.saturating_sub(graded);
        if let Some((low, high)) = sensitivity_bounds_bps(n.accepted, n.failed, ungraded) {
            ranges.push(json!({ "label": name, "lower_bps": low, "upper_bps": high }));
        }
    }
    json!({ "coverage_matrix": coverage, "cohort_economics": results, "sensitivity_bounds": ranges })
}

/// One line about a record that just arrived. Identities are the host's opaque ones.
pub fn describe(topic: &str, record: &Value) -> String {
    let body = record.get("record").unwrap_or(record);
    let text = |key: &str| body.get(key).and_then(Value::as_str).unwrap_or("unknown");
    let task: String = record.get("task_id").and_then(Value::as_str).unwrap_or("?").chars().take(6).collect();
    match (topic, body.get("kind").and_then(Value::as_str)) {
        (_, Some("coverage")) => "Coverage updated".to_owned(),
        (_, Some("gap")) => format!("Gap in the record: {}", text("reason").replace('_', " ")),
        (_, Some("version")) => format!("{} version seen", text("provider")),
        ("telemetry.lifecycle", _) => format!("Task {task} is {}", text("state")),
        ("telemetry.model", _) => {
            let model = body.get("served_model").and_then(Value::as_str).unwrap_or_else(|| text("requested_model"));
            format!("Task {task} uses {} {model} {}", text("provider"), text("requested_effort"))
        }
        ("telemetry.usage", _) => {
            let tokens = |key: &str| body[key]["value"].as_u64().map_or_else(|| "?".to_owned(), |n| n.to_string());
            format!("Task {task}: {} tokens in, {} out", tokens("input"), tokens("output"))
        }
        ("telemetry.outcome", _) => format!("Task {task} graded: {}", text("verdict").replace('_', " ")),
        _ => format!("Task {task} updated"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ento_zon_core::Ledger;

    #[test]
    fn pill_and_tables_say_what_is_missing() {
        let mut ledger = Ledger::new();
        let quiet = |report: &Report| pill(report, "live", &[]);
        assert_eq!(quiet(&ledger.report(None))["text"], "Ento-zon · no records yet");

        let mut send = |topic: &str, event: &str, record: Value| {
            let frame = json!({ "method": "event", "params": { "board_id": "b1", "topic": topic, "record":
                { "task_id": "t1", "event_id": event, "revision": 1, "record": record } } });
            ledger.ingest_line(frame.to_string().as_bytes());
        };
        let known = |n: u64| json!({ "value": n, "unit": "tokens", "method": "reported" });
        send("telemetry.model", "m", json!({ "run_id": "r", "provider": "codex", "served_model": "a" }));
        send("telemetry.usage", "u", json!({ "run_id": "r", "input": known(100), "cache_read": known(70), "output": known(20) }));
        send("telemetry.outcome", "o", json!({ "verdict": "pass" }));
        let whole = ledger.report(None);
        assert_eq!(quiet(&whole)["text"], "Ento-zon · 100% measured");
        assert_eq!(quiet(&whole)["tone"], "ok");
        let row = &tables(&whole)["cohort_economics"][0];
        assert_eq!(row["cost_per_accepted_goal"], 50);
        assert_eq!(row["eligibility"], "hold");

        let mut send = |event: &str, record: Value| {
            let frame = json!({ "method": "event", "params": { "board_id": "b1", "topic": "telemetry.usage", "record":
                { "task_id": "t1", "event_id": event, "revision": 1, "record": record } } });
            ledger.ingest_line(frame.to_string().as_bytes());
        };
        send("u2", json!({ "run_id": "r", "input": null, "output": null }));
        send("g", json!({ "kind": "gap", "reason": "reset" }));
        let part = ledger.report(None);
        let missing = warnings(&part, &ledger.validate_report(), None);
        assert_eq!(pill(&part, "live", &missing)["text"], "Ento-zon · 50% measured · 1 warning");
        assert_eq!(pill(&part, "live", &missing)["tone"], "warn");
        // A sum with an unknown part is not a total, so there is no cost either.
        let row = &tables(&part)["cohort_economics"][0];
        assert_eq!((&row["fresh_tokens"], &row["cost_per_accepted_goal"]), (&Value::Null, &Value::Null));
    }
}

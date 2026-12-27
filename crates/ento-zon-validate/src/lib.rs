use ento_zon_core::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const BPS_SCALE: u128 = 10_000;
const Z95_BPS: u128 = 19_600;
const WILSON_EXACT_MAX_N: u128 = 1_000_000_000;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ValidationPolicy {
    pub policy: String,
    pub approved: bool,
    pub minimum_metering_bps: u32,
    pub minimum_served_bps: u32,
    pub minimum_verdict_bps: u32,
    pub minimum_shared_roots: u64,
    pub coverage_drop_bps: u32,
    pub report_every_mature_roots: u64,
    pub report_every_days: u64,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            policy: "validation-proposal-1".to_owned(),
            approved: false,
            minimum_metering_bps: 9500,
            minimum_served_bps: 9500,
            minimum_verdict_bps: 9000,
            minimum_shared_roots: 10,
            coverage_drop_bps: 500,
            report_every_mature_roots: 50,
            report_every_days: 7,
        }
    }
}

#[must_use]
pub fn reaches_bps(numerator: u64, denominator: u64, threshold_bps: u32) -> bool {
    denominator > 0
        && u128::from(numerator) * BPS_SCALE
            >= u128::from(denominator) * u128::from(threshold_bps)
}

#[must_use]
pub fn sensitivity_bounds_bps(successes: u64, failures: u64, unknown: u64) -> Option<(u32, u32)> {
    let total = u128::from(successes) + u128::from(failures) + u128::from(unknown);
    if total == 0 {
        return None;
    }
    let lo_raw = (u128::from(successes) * BPS_SCALE) / total;
    let hi_num = (u128::from(successes) + u128::from(unknown)) * BPS_SCALE;
    let hi_raw = hi_num.div_ceil(total);
    let lo = u32::try_from(lo_raw.min(BPS_SCALE)).unwrap_or(10_000);
    let hi = u32::try_from(hi_raw.min(BPS_SCALE)).unwrap_or(10_000);
    Some((lo, hi.max(lo)))
}

#[must_use]
pub fn wilson_95_bps(successes: u64, total: u64) -> Option<(u32, u32)> {
    if total == 0 || successes > total {
        return None;
    }
    let s = u128::from(successes);
    let n = u128::from(total);
    if n > WILSON_EXACT_MAX_N {
        let p_lo = u32::try_from(((s * BPS_SCALE) / n).min(BPS_SCALE)).unwrap_or(10_000);
        let p_hi = u32::try_from((s * BPS_SCALE).div_ceil(n).min(BPS_SCALE)).unwrap_or(10_000);
        return Some((p_lo.saturating_sub(1), p_hi.saturating_add(1).min(10_000)));
    }
    let scale2 = BPS_SCALE * BPS_SCALE;
    let z2 = Z95_BPS * Z95_BPS;
    let center = (2 * s * scale2 + z2) * BPS_SCALE;
    let denom = 2 * n * scale2 + 2 * z2;
    let rad = 4 * s * (n - s) * scale2 + z2 * n;
    let scaled_rad = (rad * scale2).div_ceil(n);
    let root_floor = scaled_rad.isqrt();
    let root_ceil = if root_floor * root_floor == scaled_rad {
        root_floor
    } else {
        root_floor + 1
    };
    let half = Z95_BPS * root_ceil;
    let lo_raw = center.saturating_sub(half) / denom;
    let hi_raw = (center + half).div_ceil(denom);
    let lo = u32::try_from(lo_raw.min(BPS_SCALE)).unwrap_or(10_000);
    let hi = u32::try_from(hi_raw.min(BPS_SCALE)).unwrap_or(10_000);
    Some((lo, hi.max(lo)))
}

fn ratio_floor_bps(numerator: u64, denominator: u64) -> Option<u32> {
    if denominator == 0 {
        return None;
    }
    let raw = (u128::from(numerator) * BPS_SCALE) / u128::from(denominator);
    Some(u32::try_from(raw.min(BPS_SCALE)).unwrap_or(10_000))
}

fn extract_coverage(val: &Value) -> Option<(u64, u64)> {
    let obj = val.as_object()?;
    let num = obj.get("numerator").and_then(Value::as_u64);
    let den = obj.get("denominator").and_then(Value::as_u64);
    if let (Some(n), Some(d)) = (num, den)
        && d > 0
        && n <= d
    {
        return Some((n, d));
    }
    obj.get("coverage_bps")
        .and_then(Value::as_u64)
        .filter(|&b| b <= 10_000)
        .map(|b| (b, 10_000))
}

fn exact_drop_ge(prev: (u64, u64), curr: (u64, u64), drop_bps: u32) -> Option<bool> {
    let lhs = u128::from(prev.0)
        .checked_mul(u128::from(curr.1))?
        .checked_mul(BPS_SCALE)?;
    let rhs_a = u128::from(curr.0)
        .checked_mul(u128::from(prev.1))?
        .checked_mul(BPS_SCALE)?;
    let rhs_b = u128::from(prev.1)
        .checked_mul(u128::from(curr.1))?
        .checked_mul(u128::from(drop_bps))?;
    let rhs = rhs_a.checked_add(rhs_b)?;
    Some(lhs >= rhs)
}

fn new_strings(prev: &Value, curr: &Value, key: &str) -> Vec<String> {
    let prev_set: BTreeSet<&str> = prev
        .get(key)
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut added = BTreeSet::new();
    if let Some(arr) = curr.get(key).and_then(Value::as_array) {
        for item in arr.iter().filter_map(Value::as_str) {
            if !prev_set.contains(item) {
                added.insert(item.to_owned());
            }
        }
    }
    added.into_iter().collect()
}

fn lookup_str<'a>(val: &'a Value, keys: &[&str], scope_key: Option<&str>) -> Option<&'a str> {
    for &key in keys {
        if let Some(s) = val.get(key).and_then(Value::as_str) {
            return Some(s);
        }
    }
    let sk = scope_key?;
    val.get("scope")
        .and_then(|scope| scope.get(sk))
        .and_then(Value::as_str)
}

fn string_changed(
    prev: &Value,
    curr: &Value,
    keys: &[&str],
    scope_key: Option<&str>,
) -> Option<(String, String)> {
    let p = lookup_str(prev, keys, scope_key)?;
    let c = lookup_str(curr, keys, scope_key)?;
    (p != c).then(|| (p.to_owned(), c.to_owned()))
}

#[must_use]
pub fn evaluate_drift_flags(
    previous: &Value,
    current: &Value,
    policy: &ValidationPolicy,
) -> Vec<Value> {
    let mut flags = Vec::new();
    let prev_cov = extract_coverage(previous);
    let curr_cov = extract_coverage(current);
    if let (Some(prev_c), Some(curr_c)) = (prev_cov, curr_cov)
        && let Some(prev_bps) = ratio_floor_bps(prev_c.0, prev_c.1)
        && let Some(curr_bps) = ratio_floor_bps(curr_c.0, curr_c.1)
    {
        let drop_bps = prev_bps.saturating_sub(curr_bps);
        let fallback = drop_bps >= policy.coverage_drop_bps;
        let dropped = exact_drop_ge(prev_c, curr_c, policy.coverage_drop_bps).unwrap_or(fallback);
        if dropped {
            flags.push(json!({
                "kind": "coverage_drop",
                "previous_bps": prev_bps,
                "current_bps": curr_bps,
                "drop_bps": drop_bps,
            }));
        }
    }

    let enums = new_strings(previous, current, "unknown_enums");
    if !enums.is_empty() {
        flags.push(json!({ "kind": "new_enum", "values": enums }));
    }

    if let Some((prev, curr)) = string_changed(previous, current, &["cache_convention"], None) {
        flags.push(json!({
            "kind": "cache_convention_change",
            "previous": prev,
            "current": curr,
        }));
    }

    let missing = new_strings(previous, current, "missing_reasons");
    if !missing.is_empty() {
        flags.push(json!({ "kind": "new_missing_reason", "values": missing }));
    }

    if let Some((prev, curr)) =
        string_changed(previous, current, &["provider_revision"], Some("revision"))
    {
        flags.push(json!({
            "kind": "provider_revision_change",
            "previous": prev,
            "current": curr,
        }));
    }

    if let Some((prev, curr)) = string_changed(
        previous,
        current,
        &["adapter", "adapter_version"],
        Some("adapter"),
    ) {
        flags.push(json!({
            "kind": "adapter_change",
            "previous": prev,
            "current": curr,
        }));
    }

    flags
}

fn opt_u64(val: &Value, key: &str) -> Result<Option<u64>, CoreError> {
    match val.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| CoreError::Malformed(format!("{key} must be a non-negative integer"))),
    }
}

fn opt_str(val: &Value, key: &str, default: &str) -> Result<String, CoreError> {
    match val.get(key) {
        None | Some(Value::Null) => Ok(default.to_owned()),
        Some(v) => v
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| CoreError::Malformed(format!("{key} must be a string"))),
    }
}

fn threshold_for(metric: &str, decision: &str, policy: &ValidationPolicy) -> u32 {
    match metric {
        "attributable_metering" | "meter_coverage" | "metering" => policy.minimum_metering_bps,
        "served_configuration" | "attribution_coverage" | "served" => policy.minimum_served_bps,
        "verdict_coverage" | "verdicts" | "compare_acceptance" => policy.minimum_verdict_bps,
        _ if decision == "compare_acceptance" => policy.minimum_verdict_bps,
        _ => policy.minimum_metering_bps,
    }
}

fn extract_sensitivity(input: &Value) -> Result<Option<(u32, u32)>, CoreError> {
    let source = if input.get("successes").is_some()
        || input.get("failures").is_some()
        || input.get("unknown").is_some()
    {
        (input, "successes", "failures", "unknown")
    } else if input.get("s").is_some() || input.get("f").is_some() || input.get("u").is_some() {
        (input, "s", "f", "u")
    } else if let Some(outcomes) = input.get("outcomes") {
        (outcomes, "successes", "failures", "unknown")
    } else {
        return Ok(None);
    };
    let s = opt_u64(source.0, source.1)?;
    let f = opt_u64(source.0, source.2)?;
    let u = opt_u64(source.0, source.3)?;
    match (s, f, u) {
        (Some(sv), Some(fv), Some(uv)) => Ok(sensitivity_bounds_bps(sv, fv, uv)),
        _ => Ok(None),
    }
}

pub fn evaluate_eligibility_json(
    input: &Value,
    policy: Option<&ValidationPolicy>,
) -> Result<Value, CoreError> {
    if !input.is_object() {
        return Err(CoreError::Malformed(
            "eligibility input must be a JSON object".to_owned(),
        ));
    }
    let default_policy = ValidationPolicy::default();
    let pol = policy.unwrap_or(&default_policy);

    let kind = opt_str(input, "kind", "unknown")?;
    let dataset_revision = opt_str(input, "dataset_revision", "unknown")?;
    let metric = opt_str(input, "metric", "unknown")?;
    let decision = opt_str(input, "decision", "unknown")?;
    let scope = input.get("scope").cloned().unwrap_or_else(|| json!({}));
    let expiry = input.get("expiry").cloned().unwrap_or(Value::Null);
    let numerator = opt_u64(input, "numerator")?;
    let denominator = opt_u64(input, "denominator")?;

    let mut reasons = Vec::new();
    let mut halted = false;
    let mut unknown_cov = false;
    let mut hold = false;

    if input.get("privacy_leak").and_then(Value::as_bool) == Some(true)
        || input.get("unapproved_scope").and_then(Value::as_bool) == Some(true)
    {
        halted = true;
        reasons.push("privacy_or_scope_halt".to_owned());
    }
    if input.get("unsupported_schema").and_then(Value::as_bool) == Some(true) {
        halted = true;
        reasons.push("unsupported_schema".to_owned());
    }

    let threshold = threshold_for(&metric, &decision, pol);
    let interval = match (numerator, denominator) {
        (Some(n), Some(d)) if d > 0 => {
            if n > d {
                return Err(CoreError::Malformed(
                    "numerator must not exceed denominator".to_owned(),
                ));
            }
            if !reaches_bps(n, d, threshold) {
                hold = true;
                reasons.push("coverage_below_minimum".to_owned());
            }
            wilson_95_bps(n, d).map(|(lo, hi)| json!({ "lower_bps": lo, "upper_bps": hi }))
        }
        _ => {
            unknown_cov = true;
            reasons.push("missing_denominator".to_owned());
            None
        }
    };

    if kind == "synthetic-only" || kind == "synthetic" {
        hold = true;
        reasons.push("synthetic".to_owned());
    } else if kind != "observed" {
        unknown_cov = true;
        reasons.push("non_observed_kind".to_owned());
    }

    if !pol.approved {
        hold = true;
        reasons.push("policy_unapproved".to_owned());
    }

    if let Some(shared_roots) = opt_u64(input, "shared_roots")?
        && shared_roots < pol.minimum_shared_roots
    {
        hold = true;
        reasons.push("insufficient_shared_roots".to_owned());
    }

    let sensitivity_bps = extract_sensitivity(input)?
        .map(|(lo, hi)| json!({ "lower_bps": lo, "upper_bps": hi }));

    let drift_flags = match (input.get("previous"), input.get("current")) {
        (Some(prev), Some(curr)) => evaluate_drift_flags(prev, curr, pol),
        _ => Vec::new(),
    };
    if !drift_flags.is_empty() {
        hold = true;
        reasons.push("drift".to_owned());
    }

    reasons.sort_unstable();
    reasons.dedup();

    let status = if halted {
        "halt"
    } else if unknown_cov {
        "unknown"
    } else if hold {
        "hold"
    } else {
        "pass"
    };
    let eligible_for_live_selection = status == "pass" && kind == "observed" && pol.approved;

    Ok(json!({
        "kind": kind,
        "dataset_revision": dataset_revision,
        "policy": pol.policy,
        "scope": scope,
        "metric": metric,
        "decision": decision,
        "status": status,
        "reasons": reasons,
        "numerator": numerator,
        "denominator": denominator,
        "interval": interval,
        "sensitivity_bps": sensitivity_bps,
        "drift_flags": drift_flags,
        "expiry": expiry,
        "eligible_for_live_selection": eligible_for_live_selection,
    }))
}

#[cfg(kani)]
mod proofs {
    use super::{reaches_bps, sensitivity_bounds_bps};

    #[kani::proof]
    fn reaches_bps_monotonic() {
        let n1: u16 = kani::any();
        let delta: u16 = kani::any();
        let d: u16 = kani::any();
        let threshold: u16 = kani::any();
        kani::assume(threshold <= 10_000);
        let n1_u64 = u64::from(n1);
        let n2_u64 = n1_u64.saturating_add(u64::from(delta));
        let d_u64 = u64::from(d);
        let th_u32 = u32::from(threshold);
        kani::assert(!reaches_bps(n1_u64, 0, th_u32), "zero denominator is false");
        if reaches_bps(n1_u64, d_u64, th_u32) {
            kani::assert(reaches_bps(n2_u64, d_u64, th_u32), "reaches_bps is monotonic");
        }
    }

    #[kani::proof]
    fn sensitivity_bounds_ordered() {
        let s: u16 = kani::any();
        let f: u16 = kani::any();
        let u: u16 = kani::any();
        let res = sensitivity_bounds_bps(u64::from(s), u64::from(f), u64::from(u));
        if s == 0 && f == 0 && u == 0 {
            kani::assert(res.is_none(), "zero total yields None");
        } else if let Some((lo, hi)) = res {
            kani::assert(lo <= hi, "lo must not exceed hi");
            kani::assert(hi <= 10_000, "hi must not exceed 10_000 bps");
        } else {
            kani::assert(false, "non-zero total must yield Some");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ValidationPolicy, evaluate_drift_flags, evaluate_eligibility_json, reaches_bps,
        sensitivity_bounds_bps, wilson_95_bps,
    };
    use serde_json::{Value, json};

    const ELIGIBILITY_FIXTURE: &str = include_str!("../../../specs/fixtures/eligibility.json");

    fn require(cond: bool, msg: &str) -> Result<(), Box<dyn std::error::Error>> {
        if cond { Ok(()) } else { Err(msg.into()) }
    }

    #[test]
    fn eligibility_fixture_holds() -> Result<(), Box<dyn std::error::Error>> {
        let input: Value = serde_json::from_str(ELIGIBILITY_FIXTURE)?;
        let out = evaluate_eligibility_json(&input, None)?;
        require(out["status"] == "hold", "expected hold status")?;
        require(
            out["eligible_for_live_selection"] == false,
            "synthetic fixture must not be eligible for live selection",
        )?;
        let reasons = out["reasons"]
            .as_array()
            .ok_or("reasons must be an array")?;
        require(
            reasons.iter().any(|r| r == "coverage_below_minimum"),
            "missing coverage_below_minimum reason",
        )?;
        require(
            reasons.iter().any(|r| r == "synthetic"),
            "missing synthetic reason",
        )?;
        Ok(())
    }

    #[test]
    fn observed_approved_passes() -> Result<(), Box<dyn std::error::Error>> {
        let policy = ValidationPolicy {
            approved: true,
            ..ValidationPolicy::default()
        };
        let input = json!({
            "kind": "observed",
            "dataset_revision": "obs-1",
            "metric": "attributable_metering",
            "decision": "compare_consumption",
            "numerator": 95,
            "denominator": 100
        });
        let out = evaluate_eligibility_json(&input, Some(&policy))?;
        require(out["status"] == "pass", "expected pass status")?;
        require(
            out["eligible_for_live_selection"] == true,
            "expected live eligibility",
        )?;
        require(
            out["reasons"].as_array().is_some_and(Vec::is_empty),
            "expected empty reasons",
        )?;
        Ok(())
    }

    #[test]
    fn integer_helpers_exact() -> Result<(), Box<dyn std::error::Error>> {
        require(reaches_bps(95, 100, 9500), "95/100 reaches 9500")?;
        require(!reaches_bps(94, 100, 9500), "94/100 below 9500")?;
        require(!reaches_bps(1, 0, 0), "zero denominator never reaches")?;
        require(
            sensitivity_bounds_bps(85, 5, 10) == Some((8500, 9500)),
            "sensitivity 85/5/10 must equal (8500, 9500)",
        )?;
        require(
            sensitivity_bounds_bps(0, 0, 0).is_none(),
            "zero sensitivity total must be None",
        )?;
        require(
            wilson_95_bps(90, 100) == Some((8256, 9448)),
            "wilson 90/100 mismatch",
        )?;
        require(
            wilson_95_bps(0, 10) == Some((0, 2776)),
            "wilson 0/10 mismatch",
        )?;
        require(
            wilson_95_bps(10, 10) == Some((7224, 10_000)),
            "wilson 10/10 mismatch",
        )?;
        require(wilson_95_bps(11, 10).is_none(), "invalid wilson input")?;
        Ok(())
    }

    #[test]
    fn drift_flags_detect_all_six() -> Result<(), Box<dyn std::error::Error>> {
        let policy = ValidationPolicy::default();
        let prev = json!({
            "numerator": 96,
            "denominator": 100,
            "unknown_enums": ["a"],
            "cache_convention": "inclusive",
            "missing_reasons": ["none"],
            "provider_revision": "rev-1",
            "adapter_version": "adp-1"
        });
        let curr = json!({
            "numerator": 90,
            "denominator": 100,
            "unknown_enums": ["a", "b"],
            "cache_convention": "exclusive",
            "missing_reasons": ["none", "dropped"],
            "provider_revision": "rev-2",
            "adapter_version": "adp-2"
        });
        let flags = evaluate_drift_flags(&prev, &curr, &policy);
        let expected = [
            "coverage_drop",
            "new_enum",
            "cache_convention_change",
            "new_missing_reason",
            "provider_revision_change",
            "adapter_change",
        ];
        for kind in expected {
            require(
                flags.iter().any(|f| f["kind"] == kind),
                &format!("missing drift flag: {kind}"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn rejects_invalid_bounds_and_halts_on_privacy() -> Result<(), Box<dyn std::error::Error>> {
        let bad = json!({ "numerator": 101, "denominator": 100 });
        require(
            evaluate_eligibility_json(&bad, None).is_err(),
            "numerator > denominator must error",
        )?;
        let leak = json!({
            "kind": "observed",
            "numerator": 100,
            "denominator": 100,
            "privacy_leak": true
        });
        let out = evaluate_eligibility_json(&leak, None)?;
        require(out["status"] == "halt", "privacy leak must halt")?;
        require(
            out["eligible_for_live_selection"] == false,
            "halted output must not be eligible",
        )?;
        Ok(())
    }
}

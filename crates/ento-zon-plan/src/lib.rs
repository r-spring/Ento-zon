use ento_zon_core::CoreError;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const MAX_STEPS: usize = 40;
const MOST_OPEN: u32 = 32;
const MOST_TOTAL: u32 = 1000;
const MOST_DEPTH: u32 = 8;
const MOST_RUNNING: u32 = 32;

fn has_bad_control(s: &str, one_line: bool) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}')
            || (one_line && c.is_control())
    })
}

fn is_valid_step_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn is_blocked_dir(name: &str) -> bool {
    name.eq_ignore_ascii_case(".git")
        || name.eq_ignore_ascii_case(".entomatica")
        || name.eq_ignore_ascii_case(".entomatical")
}

fn is_safe_rel(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 300
        && !s.starts_with('/')
        && !s.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '\\' | ':' | '*' | '?' | '[' | ']' | '{' | '}' | '"' | '<' | '>' | '|'
                )
        })
        && s.split('/').all(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && !p.ends_with('.')
                && !p.ends_with(' ')
                && !is_blocked_dir(p)
        })
}

fn normalize_rel(path: &str) -> &str {
    let mut trimmed = path.trim();
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    trimmed.trim_end_matches('/')
}

fn paths_overlap(a: &str, b: &str) -> bool {
    let na = normalize_rel(a);
    let nb = normalize_rel(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    na == nb
        || (nb.starts_with(na) && nb.as_bytes().get(na.len()) == Some(&b'/'))
        || (na.starts_with(nb) && na.as_bytes().get(nb.len()) == Some(&b'/'))
}

fn req_text(
    obj: &Map<String, Value>,
    key: &str,
    cap: usize,
    one_line: bool,
) -> Result<String, CoreError> {
    let s = obj
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| CoreError::Malformed(format!("{key} must be a non-empty string")))?;
    if s.trim().is_empty() || s.chars().count() > cap || has_bad_control(s, one_line) {
        return Err(CoreError::Malformed(format!(
            "{key} must be valid text up to {cap} characters"
        )));
    }
    Ok(s.to_owned())
}

fn opt_text(
    obj: &Map<String, Value>,
    key: &str,
    cap: usize,
    one_line: bool,
) -> Result<Option<String>, CoreError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let s = v
                .as_str()
                .ok_or_else(|| CoreError::Malformed(format!("{key} must be a string")))?;
            if s.trim().is_empty() || s.chars().count() > cap || has_bad_control(s, one_line) {
                return Err(CoreError::Malformed(format!(
                    "{key} must be valid text up to {cap} characters"
                )));
            }
            Ok(Some(s.to_owned()))
        }
    }
}

fn opt_str_list(
    obj: &Map<String, Value>,
    key: &str,
    require_safe_rel: bool,
) -> Result<Vec<String>, CoreError> {
    let Some(val) = obj.get(key) else {
        return Ok(Vec::new());
    };
    if val.is_null() {
        return Ok(Vec::new());
    }
    let arr = val
        .as_array()
        .ok_or_else(|| CoreError::Malformed(format!("{key} must be an array of strings")))?;
    if arr.len() > 20 {
        return Err(CoreError::Malformed(format!("{key} exceeds 20 items")));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item
            .as_str()
            .ok_or_else(|| CoreError::Malformed(format!("{key} entries must be strings")))?;
        if s.trim().is_empty() || s.chars().count() > 200 || has_bad_control(s, true) {
            return Err(CoreError::Malformed(format!(
                "{key} entry must be one line up to 200 characters"
            )));
        }
        if require_safe_rel && !is_safe_rel(normalize_rel(s)) {
            return Err(CoreError::Malformed(format!(
                "{key} entry is not a safe relative path"
            )));
        }
        out.push(s.to_owned());
    }
    Ok(out)
}

fn parse_delegation(val: Option<&Value>) -> Result<Option<Value>, CoreError> {
    let Some(v) = val else {
        return Ok(None);
    };
    if v.is_null() {
        return Ok(None);
    }
    let obj = v
        .as_object()
        .ok_or_else(|| CoreError::Malformed("delegation must be an object".to_owned()))?;
    let bound = |key: &str, max: u32| -> Result<u32, CoreError> {
        let raw = obj
            .get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| CoreError::Malformed(format!("delegation.{key} must be integer")))?;
        let n = u32::try_from(raw)
            .map_err(|_| CoreError::Malformed(format!("delegation.{key} out of range")))?;
        if !(1..=max).contains(&n) {
            return Err(CoreError::Malformed(format!(
                "delegation.{key} must be 1..={max}"
            )));
        }
        Ok(n)
    };
    Ok(Some(json!({
        "open": bound("open", MOST_OPEN)?,
        "total": bound("total", MOST_TOTAL)?,
        "depth": bound("depth", MOST_DEPTH)?,
        "running": bound("running", MOST_RUNNING)?,
    })))
}

struct ParsedStep {
    id: String,
    files: Vec<String>,
    after: Vec<String>,
    plan_json: Value,
    rationale_json: Value,
}

/// Returns `true` iff a 3x3 adjacency matrix (`edges[u * 3 + v]` = edge `u -> v`)
/// is acyclic (rejects self-loops, 2-cycles, and 3-cycles) via iterative Kahn sort.
#[must_use]
pub fn is_acyclic_3x3(edges: &[bool; 9]) -> bool {
    let mut in_deg = [0u8; 3];
    let mut v = 0usize;
    while v < 3 {
        let mut u = 0usize;
        while u < 3 {
            if edges[u * 3 + v] {
                in_deg[v] = in_deg[v].saturating_add(1);
            }
            u += 1;
        }
        v += 1;
    }
    let mut removed = [false; 3];
    let mut count = 0usize;
    let mut round = 0usize;
    while round < 3 {
        let mut found = 3usize;
        let mut i = 0usize;
        while i < 3 {
            if !removed[i] && in_deg[i] == 0 {
                found = i;
                break;
            }
            i += 1;
        }
        if found == 3 {
            break;
        }
        removed[found] = true;
        count += 1;
        let mut w = 0usize;
        while w < 3 {
            if edges[found * 3 + w] {
                in_deg[w] = in_deg[w].saturating_sub(1);
            }
            w += 1;
        }
        round += 1;
    }
    count == 3
}

fn validate_dag_and_ownership(steps: &[ParsedStep]) -> Result<Vec<usize>, CoreError> {
    let n = steps.len();
    let mut index_by_id = BTreeMap::new();
    for (idx, step) in steps.iter().enumerate() {
        if index_by_id.insert(step.id.as_str(), idx).is_some() {
            return Err(CoreError::Malformed(format!(
                "duplicate step id '{}'",
                step.id
            )));
        }
    }

    let mut in_deg = vec![0usize; n];
    let mut dependents = vec![Vec::<usize>::new(); n];
    for (idx, step) in steps.iter().enumerate() {
        let mut seen_after = BTreeSet::new();
        for dep_id in &step.after {
            let Some(&dep_idx) = index_by_id.get(dep_id.as_str()) else {
                return Err(CoreError::Malformed(format!(
                    "step '{}' references unknown dependency '{dep_id}'",
                    step.id
                )));
            };
            if dep_idx == idx {
                return Err(CoreError::Malformed(format!(
                    "step '{}' cannot depend on itself",
                    step.id
                )));
            }
            if seen_after.insert(dep_idx) {
                dependents[dep_idx].push(idx);
                in_deg[idx] += 1;
            }
        }
    }

    let mut queue = VecDeque::new();
    for (idx, &deg) in in_deg.iter().enumerate() {
        if deg == 0 {
            queue.push_back(idx);
        }
    }

    let mut order = Vec::with_capacity(n);
    let mut ancestors = vec![0u64; n];
    while let Some(u) = queue.pop_front() {
        order.push(u);
        let u_mask = ancestors[u] | (1u64 << u);
        for &v in &dependents[u] {
            ancestors[v] |= u_mask;
            in_deg[v] = in_deg[v].saturating_sub(1);
            if in_deg[v] == 0 {
                queue.push_back(v);
            }
        }
    }

    if order.len() != n {
        return Err(CoreError::Malformed(
            "plan contains a dependency cycle".to_owned(),
        ));
    }

    for i in 0..n {
        for j in (i + 1)..n {
            let ordered = (ancestors[i] & (1u64 << j)) != 0 || (ancestors[j] & (1u64 << i)) != 0;
            if ordered {
                continue;
            }
            for f_i in &steps[i].files {
                for f_j in &steps[j].files {
                    if paths_overlap(f_i, f_j) {
                        let id_i = &steps[i].id;
                        let id_j = &steps[j].id;
                        return Err(CoreError::Malformed(format!(
                            "write overlap '{f_i}' vs '{f_j}' between unordered '{id_i}' & '{id_j}'"
                        )));
                    }
                }
            }
        }
    }

    Ok(order)
}

pub fn compile_plan_json(input: &Value, evidence: &Value) -> Result<Value, CoreError> {
    let top = input
        .as_object()
        .ok_or_else(|| CoreError::Malformed("plan input must be a JSON object".to_owned()))?;
    let name = req_text(top, "name", 60, true)?;
    let steps_arr = top
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::Malformed("steps must be a non-empty array".to_owned()))?;
    if steps_arr.is_empty() {
        return Err(CoreError::Malformed(
            "steps must contain at least one step".to_owned(),
        ));
    }
    if steps_arr.len() > MAX_STEPS {
        return Err(CoreError::Malformed(format!(
            "plan exceeds MAX_STEPS ({MAX_STEPS})"
        )));
    }

    let evidence_kind = evidence
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let evidence_steps = evidence.get("steps").and_then(Value::as_object);

    let mut parsed_steps = Vec::with_capacity(steps_arr.len());
    for raw_step in steps_arr {
        let obj = raw_step
            .as_object()
            .ok_or_else(|| CoreError::Malformed("each step must be a JSON object".to_owned()))?;
        let id = req_text(obj, "id", 40, true)?;
        if !is_valid_step_id(&id) {
            return Err(CoreError::Malformed(format!(
                "step id '{id}' must match [a-z0-9][a-z0-9-]{{0,39}}"
            )));
        }
        let title = req_text(obj, "title", 200, true)?;
        let goal = req_text(obj, "goal", 4000, false)?;
        let files = opt_str_list(obj, "files", true)?;
        let avoid = opt_str_list(obj, "avoid", false)?;
        let reads = opt_str_list(obj, "reads", true)?;
        let after = opt_str_list(obj, "after", false)?;
        let checks = opt_str_list(obj, "checks", false)?;
        let provider = opt_text(obj, "provider", 200, true)?;
        let model = opt_text(obj, "model", 200, true)?;
        let effort = opt_text(obj, "effort", 200, true)?;
        let permission = opt_text(obj, "permission", 200, true)?;
        let may_open = match obj.get("may_open") {
            None | Some(Value::Null) => false,
            Some(v) => v
                .as_bool()
                .ok_or_else(|| CoreError::Malformed("may_open must be a boolean".to_owned()))?,
        };
        let delegation = parse_delegation(obj.get("delegation"))?;

        let mut step_map = Map::new();
        step_map.insert("id".to_owned(), json!(id));
        step_map.insert("title".to_owned(), json!(title));
        step_map.insert("goal".to_owned(), json!(goal));
        if !files.is_empty() {
            step_map.insert("files".to_owned(), json!(files));
        }
        if !avoid.is_empty() {
            step_map.insert("avoid".to_owned(), json!(avoid));
        }
        if !reads.is_empty() {
            step_map.insert("reads".to_owned(), json!(reads));
        }
        if !after.is_empty() {
            step_map.insert("after".to_owned(), json!(after));
        }
        if !checks.is_empty() {
            step_map.insert("checks".to_owned(), json!(checks));
        }
        if let Some(p) = provider {
            step_map.insert("provider".to_owned(), json!(p));
        }
        if let Some(m) = model {
            step_map.insert("model".to_owned(), json!(m));
        }
        if let Some(e) = effort {
            step_map.insert("effort".to_owned(), json!(e));
        }
        if let Some(pm) = permission {
            step_map.insert("permission".to_owned(), json!(pm));
        }
        if may_open {
            step_map.insert("may_open".to_owned(), json!(true));
        }
        if let Some(d) = delegation {
            step_map.insert("delegation".to_owned(), d);
        }

        let step_ev = evidence_steps.and_then(|m| m.get(&id));
        let rationale_json = json!({
            "id": id,
            "rubric": obj
                .get("rubric")
                .or_else(|| step_ev.and_then(|e| e.get("rubric")))
                .cloned()
                .unwrap_or(Value::Null),
            "evidence_level": step_ev
                .and_then(|e| e.get("evidence_level"))
                .cloned()
                .unwrap_or_else(|| json!("held")),
            "uncertainty": step_ev
                .and_then(|e| e.get("uncertainty"))
                .cloned()
                .unwrap_or(Value::Null),
            "criteria": obj.get("criteria").cloned().unwrap_or_else(|| json!([])),
            "open_questions": obj
                .get("open_questions")
                .cloned()
                .unwrap_or_else(|| json!([])),
        });

        parsed_steps.push(ParsedStep {
            id,
            files,
            after,
            plan_json: Value::Object(step_map),
            rationale_json,
        });
    }

    let order = validate_dag_and_ownership(&parsed_steps)?;
    let ordered_plan_steps: Vec<Value> = order
        .iter()
        .map(|&idx| parsed_steps[idx].plan_json.clone())
        .collect();
    let ordered_rationale_steps: Vec<Value> = order
        .iter()
        .map(|&idx| parsed_steps[idx].rationale_json.clone())
        .collect();

    Ok(json!({
        "plan_v2": {
            "v": 2,
            "name": name,
            "review": "checks",
            "steps": ordered_plan_steps,
        },
        "rationale_sidecar": {
            "held_until_g6": true,
            "evidence_kind": evidence_kind,
            "steps": ordered_rationale_steps,
        },
        "held_until_g6": true,
    }))
}

#[cfg(kani)]
mod proofs {
    use super::is_acyclic_3x3;

    #[kani::proof]
    #[kani::unwind(10)]
    fn rejects_self_loops_and_two_cycles() {
        let edges: [bool; 9] = kani::any();
        let has_self_loop = edges[0] || edges[4] || edges[8];
        let has_two_cycle =
            (edges[1] && edges[3]) || (edges[2] && edges[6]) || (edges[5] && edges[7]);
        if has_self_loop || has_two_cycle {
            kani::assert(
                !is_acyclic_3x3(&edges),
                "self-loops and 2-cycles must be rejected",
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_STEPS, compile_plan_json, is_acyclic_3x3};
    use serde_json::{Value, json};

    fn require(cond: bool, msg: &str) -> Result<(), Box<dyn std::error::Error>> {
        if cond { Ok(()) } else { Err(msg.into()) }
    }

    #[test]
    fn compiles_valid_plan_v2_and_holds_g6() -> Result<(), Box<dyn std::error::Error>> {
        let draft = json!({
            "name": "Example Plan",
            "held_until_g6": false,
            "steps": [
                {
                    "id": "step-b",
                    "title": "Verify output",
                    "goal": "Run check on compiled files",
                    "files": ["src/a.rs"],
                    "after": ["step-a"],
                    "checks": ["unit"],
                    "provider": "fixture",
                    "model": "model-b",
                    "effort": "medium",
                    "permission": "read_only",
                    "may_open": true,
                    "delegation": { "open": 2, "total": 10, "depth": 2, "running": 2 }
                },
                {
                    "id": "step-a",
                    "title": "Write module",
                    "goal": "Implement module A",
                    "files": ["src/a.rs"],
                    "reads": ["specs/04-validation.md"],
                    "avoid": ["src/b.rs"]
                }
            ]
        });
        let out = compile_plan_json(&draft, &json!({ "kind": "synthetic-only" }))?;
        require(out["held_until_g6"] == true, "held_until_g6 must stay true")?;
        require(
            out["rationale_sidecar"]["held_until_g6"] == true,
            "sidecar held_until_g6 must stay true",
        )?;
        let plan = &out["plan_v2"];
        require(plan["v"] == 2, "plan v must be 2")?;
        require(plan["review"] == "checks", "plan review must be checks")?;
        let steps = plan["steps"].as_array().ok_or("steps must be array")?;
        require(steps.len() == 2, "expected 2 steps")?;
        require(steps[0]["id"] == "step-a", "step-a must sort before step-b")?;
        require(steps[0].get("may_open").is_none(), "false may_open omitted")?;
        require(steps[0].get("after").is_none(), "empty after omitted")?;
        require(steps[1]["id"] == "step-b", "step-b second")?;
        require(steps[1]["may_open"] == true, "true may_open preserved")?;
        require(
            steps[1]["delegation"]["open"] == 2,
            "delegation fields preserved",
        )?;
        Ok(())
    }

    #[test]
    fn rejects_cycle_dangling_and_overlap() -> Result<(), Box<dyn std::error::Error>> {
        let cycle = json!({
            "name": "Cycle",
            "steps": [
                { "id": "a", "title": "A", "goal": "do A", "after": ["b"] },
                { "id": "b", "title": "B", "goal": "do B", "after": ["a"] }
            ]
        });
        require(
            compile_plan_json(&cycle, &json!({})).is_err(),
            "cycle must be rejected",
        )?;

        let dangling = json!({
            "name": "Dangling",
            "steps": [
                { "id": "a", "title": "A", "goal": "do A", "after": ["missing"] }
            ]
        });
        require(
            compile_plan_json(&dangling, &json!({})).is_err(),
            "dangling after must be rejected",
        )?;

        let overlap = json!({
            "name": "Overlap",
            "steps": [
                { "id": "a", "title": "A", "goal": "do A", "files": ["src/core"] },
                { "id": "b", "title": "B", "goal": "do B", "files": ["src/core/lib.rs"] }
            ]
        });
        require(
            compile_plan_json(&overlap, &json!({})).is_err(),
            "unordered overlapping files must be rejected",
        )?;

        let many_steps: Vec<Value> = (0..=MAX_STEPS)
            .map(|i| json!({ "id": format!("s-{i}"), "title": "T", "goal": "G" }))
            .collect();
        let too_many = json!({ "name": "Too many", "steps": many_steps });
        require(
            compile_plan_json(&too_many, &json!({})).is_err(),
            "exceeding MAX_STEPS must be rejected",
        )?;

        let chain = [false, true, false, false, false, true, false, false, false];
        require(is_acyclic_3x3(&chain), "chain 0->1->2 must be acyclic")?;
        let loop2 = [false, true, false, true, false, false, false, false, false];
        require(!is_acyclic_3x3(&loop2), "2-cycle must be rejected")?;
        Ok(())
    }
}

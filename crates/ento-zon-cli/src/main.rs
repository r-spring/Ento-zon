//! Ento-zon standalone CLI and native Entomatica Add-on Protocol v2 binary.

mod addon;
mod dashboard;
mod io_util;

use addon::AddonOptions;
use ento_zon_core::{CoreError, FrameValidation, Ledger, PROTOCOL};
use ento_zon_plan::compile_plan_json;
use ento_zon_select::{classify_json, recommend_json};
use ento_zon_store::{Retention, Store};
use ento_zon_validate::{ValidationPolicy, evaluate_eligibility_json};
use io_util::{MAX_INPUT_BYTES, MAX_JSON_FILE_BYTES};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const EXIT_OK: u8 = 0;
const EXIT_USAGE: u8 = 2;
const EXIT_MALFORMED: u8 = 3;
const EXIT_UNSUPPORTED: u8 = 4;
const EXIT_INCOMPLETE: u8 = 5;
const EXIT_RESOURCE: u8 = 6;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(&args);
    ExitCode::from(code)
}

fn run(args: &[String]) -> u8 {
    let Some(cmd) = args.first().map(String::as_str) else {
        // Entomatica starts a managed add-on without arguments and names its bus in the environment.
        if std::env::var_os("ENTOMATICA_ADDON_BUS").is_some_and(|bus| !bus.is_empty()) {
            return cmd_addon(&[]);
        }
        io_util::write_stderr_line(
            "usage: ento-zon <version|validate|summarize|replay|eligibility|classify|recommend|plan|addon|purge> ...",
        );
        return EXIT_USAGE;
    };
    let rest = args.get(1..).unwrap_or(&[]);

    match cmd {
        "version" => cmd_version(rest),
        "validate" => cmd_validate(rest),
        "summarize" => cmd_summarize(rest),
        "replay" => cmd_replay(rest),
        "eligibility" => cmd_eligibility(rest),
        "classify" => cmd_classify(rest),
        "recommend" => cmd_recommend(rest),
        "plan" => cmd_plan(rest),
        "addon" => cmd_addon(rest),
        "purge" => cmd_purge(rest),
        _ => {
            io_util::write_stderr_line(&format!("unknown command: {cmd}"));
            EXIT_USAGE
        }
    }
}

fn cmd_version(args: &[String]) -> u8 {
    if args.len() != 1 || args.first().map(String::as_str) != Some("--json") {
        io_util::write_stderr_line("usage: ento-zon version --json");
        return EXIT_USAGE;
    }
    let payload = json!({
        "name": "ento-zon",
        "version": env!("CARGO_PKG_VERSION"),
        "protocol": PROTOCOL,
        "crates": {
            "core": env!("CARGO_PKG_VERSION"),
            "validate": env!("CARGO_PKG_VERSION"),
            "select": env!("CARGO_PKG_VERSION"),
            "plan": env!("CARGO_PKG_VERSION"),
            "store": env!("CARGO_PKG_VERSION"),
            "cli": env!("CARGO_PKG_VERSION"),
        },
        "proofs": {
            "kani": "ci",
            "verus": "spec",
        }
    });
    match io_util::write_json_stdout(&payload) {
        Ok(()) => EXIT_OK,
        Err(err) => fail_core(&err),
    }
}

fn cmd_validate(args: &[String]) -> u8 {
    if args.len() != 1 || args.first().map(String::as_str) != Some("--stdin") {
        io_util::write_stderr_line("usage: ento-zon validate --stdin");
        return EXIT_USAGE;
    }
    let bytes = match io_util::read_stdin_bounded(MAX_INPUT_BYTES) {
        Ok(b) => b,
        Err(err) => return fail_core(&err),
    };
    let mut ledger = Ledger::new();
    ledger.ingest_bytes(&bytes);
    let report = ledger.validate_report();
    let val = match serde_json::to_value(&report) {
        Ok(v) => v,
        Err(e) => return fail_core(&CoreError::Malformed(e.to_string())),
    };
    if let Err(err) = io_util::write_json_stdout(&val) {
        return fail_core(&err);
    }
    exit_for_validation(&report)
}

fn cmd_summarize(args: &[String]) -> u8 {
    if args.len() != 1 || args.first().map(String::as_str) != Some("--stdin") {
        io_util::write_stderr_line("usage: ento-zon summarize --stdin");
        return EXIT_USAGE;
    }
    let bytes = match io_util::read_stdin_bounded(MAX_INPUT_BYTES) {
        Ok(b) => b,
        Err(err) => return fail_core(&err),
    };
    emit_summary(&bytes)
}

fn cmd_replay(args: &[String]) -> u8 {
    let input = match parse_flag_values(args, &["--input"], &[]) {
        Ok(m) => m,
        Err(msg) => {
            io_util::write_stderr_line(&msg);
            return EXIT_USAGE;
        }
    };
    let Some(path) = input.get("--input") else {
        io_util::write_stderr_line("usage: ento-zon replay --input FILE");
        return EXIT_USAGE;
    };
    let bytes = match io_util::read_regular_file(Path::new(path), MAX_INPUT_BYTES) {
        Ok(b) => b,
        Err(err) => return fail_core(&err),
    };
    emit_summary(&bytes)
}

fn emit_summary(bytes: &[u8]) -> u8 {
    let mut ledger = Ledger::new();
    ledger.ingest_bytes(bytes);
    let summary = ledger.summarize();
    let val = match serde_json::to_value(&summary) {
        Ok(v) => v,
        Err(e) => return fail_core(&CoreError::Malformed(e.to_string())),
    };
    if let Err(err) = io_util::write_json_stdout(&val) {
        return fail_core(&err);
    }
    exit_for_validation(&summary.validation)
}

fn cmd_eligibility(args: &[String]) -> u8 {
    let flags = match parse_flag_values(args, &["--input", "--policy"], &[]) {
        Ok(m) => m,
        Err(msg) => {
            io_util::write_stderr_line(&msg);
            return EXIT_USAGE;
        }
    };
    let Some(input_path) = flags.get("--input") else {
        io_util::write_stderr_line("usage: ento-zon eligibility --input FILE [--policy FILE]");
        return EXIT_USAGE;
    };
    let input_val = match read_json(input_path) {
        Ok(v) => v,
        Err(err) => return fail_core(&err),
    };
    let policy: Option<ValidationPolicy> = if let Some(policy_path) = flags.get("--policy") {
        let pval = match read_json(policy_path) {
            Ok(v) => v,
            Err(err) => return fail_core(&err),
        };
        match serde_json::from_value(pval) {
            Ok(p) => Some(p),
            Err(e) => return fail_core(&CoreError::Malformed(format!("invalid policy: {e}"))),
        }
    } else {
        None
    };

    let result = match evaluate_eligibility_json(&input_val, policy.as_ref()) {
        Ok(v) => v,
        Err(err) => return fail_core(&err),
    };
    match io_util::write_json_stdout(&result) {
        Ok(()) => EXIT_OK,
        Err(err) => fail_core(&err),
    }
}

fn cmd_classify(args: &[String]) -> u8 {
    let flags = match parse_flag_values(args, &["--input"], &[]) {
        Ok(m) => m,
        Err(msg) => {
            io_util::write_stderr_line(&msg);
            return EXIT_USAGE;
        }
    };
    let Some(input_path) = flags.get("--input") else {
        io_util::write_stderr_line("usage: ento-zon classify --input FILE");
        return EXIT_USAGE;
    };
    let input_val = match read_json(input_path) {
        Ok(v) => v,
        Err(err) => return fail_core(&err),
    };
    let result = match classify_json(&input_val) {
        Ok(v) => v,
        Err(err) => return fail_core(&err),
    };
    match io_util::write_json_stdout(&result) {
        Ok(()) => EXIT_OK,
        Err(err) => fail_core(&err),
    }
}

fn cmd_recommend(args: &[String]) -> u8 {
    let flags = match parse_flag_values(args, &["--profile", "--evidence", "--policy"], &[]) {
        Ok(m) => m,
        Err(msg) => {
            io_util::write_stderr_line(&msg);
            return EXIT_USAGE;
        }
    };
    let (Some(profile_p), Some(evidence_p), Some(policy_p)) = (
        flags.get("--profile"),
        flags.get("--evidence"),
        flags.get("--policy"),
    ) else {
        io_util::write_stderr_line(
            "usage: ento-zon recommend --profile FILE --evidence FILE --policy FILE",
        );
        return EXIT_USAGE;
    };

    let (profile, evidence, policy) = match (read_json(profile_p), read_json(evidence_p), read_json(policy_p)) {
        (Ok(pr), Ok(ev), Ok(po)) => (pr, ev, po),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return fail_core(&e),
    };
    let result = match recommend_json(&profile, &evidence, &policy) {
        Ok(v) => v,
        Err(err) => return fail_core(&err),
    };
    match io_util::write_json_stdout(&result) {
        Ok(()) => EXIT_OK,
        Err(err) => fail_core(&err),
    }
}

fn cmd_plan(args: &[String]) -> u8 {
    let flags = match parse_flag_values(args, &["--input", "--evidence"], &[]) {
        Ok(m) => m,
        Err(msg) => {
            io_util::write_stderr_line(&msg);
            return EXIT_USAGE;
        }
    };
    let (Some(input_p), Some(evidence_p)) = (flags.get("--input"), flags.get("--evidence")) else {
        io_util::write_stderr_line("usage: ento-zon plan --input FILE --evidence FILE");
        return EXIT_USAGE;
    };

    let (input_val, evidence_val) = match (read_json(input_p), read_json(evidence_p)) {
        (Ok(i), Ok(e)) => (i, e),
        (Err(e), _) | (_, Err(e)) => return fail_core(&e),
    };
    let result = match compile_plan_json(&input_val, &evidence_val) {
        Ok(v) => v,
        Err(err) => return fail_core(&err),
    };
    match io_util::write_json_stdout(&result) {
        Ok(()) => EXIT_OK,
        Err(err) => fail_core(&err),
    }
}

fn cmd_addon(args: &[String]) -> u8 {
    let flags = match parse_flag_values(args, &["--bus", "--store", "--retention"], &["--stdio"]) {
        Ok(m) => m,
        Err(msg) => {
            io_util::write_stderr_line(&msg);
            return EXIT_USAGE;
        }
    };
    let stdio = flags.contains_key("--stdio");
    let bus = flags.get("--bus").cloned();
    if stdio && bus.is_some() {
        io_util::write_stderr_line("pass either --bus <endpoint> or --stdio, not both");
        return EXIT_USAGE;
    }
    let retention = match flags.get("--retention") {
        Some(raw) => match Retention::parse(raw) {
            Ok(r) => Some(r),
            Err(err) => return fail_core(&err),
        },
        None => None,
    };
    let opts = AddonOptions {
        bus,
        stdio,
        store_dir: flags.get("--store").map(PathBuf::from),
        retention,
    };
    match addon::run_addon(opts) {
        Ok(()) => EXIT_OK,
        Err(err) => fail_core(&err),
    }
}

fn cmd_purge(args: &[String]) -> u8 {
    let flags = match parse_flag_values(args, &["--store"], &[]) {
        Ok(m) => m,
        Err(msg) => {
            io_util::write_stderr_line(&msg);
            return EXIT_USAGE;
        }
    };
    let Some(store_dir) = flags.get("--store") else {
        io_util::write_stderr_line("usage: ento-zon purge --store DIR");
        return EXIT_USAGE;
    };
    let mut store = match Store::open(Path::new(store_dir), Retention::Keep) {
        Ok(s) => s,
        Err(err) => return fail_core(&err),
    };
    if let Err(err) = store.purge() {
        return fail_core(&err);
    }
    match io_util::write_json_stdout(&json!({ "purged": true, "store": store_dir })) {
        Ok(()) => EXIT_OK,
        Err(err) => fail_core(&err),
    }
}

fn read_json(path: &str) -> Result<serde_json::Value, CoreError> {
    let bytes = io_util::read_regular_file(Path::new(path), MAX_JSON_FILE_BYTES)?;
    io_util::parse_json_file(&bytes)
}

fn parse_flag_values(
    args: &[String],
    valued_flags: &[&str],
    bool_flags: &[&str],
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut map = std::collections::BTreeMap::new();
    let mut idx: usize = 0;
    while let Some(arg) = args.get(idx) {
        let key = arg.as_str();
        if bool_flags.contains(&key) {
            if map.insert(key.to_owned(), String::new()).is_some() {
                return Err(format!("duplicate flag: {key}"));
            }
            idx = idx.saturating_add(1);
            continue;
        }
        if valued_flags.contains(&key) {
            let Some(val) = args.get(idx.saturating_add(1)) else {
                return Err(format!("missing value for flag: {key}"));
            };
            if map.insert(key.to_owned(), val.clone()).is_some() {
                return Err(format!("duplicate flag: {key}"));
            }
            idx = idx.saturating_add(2);
            continue;
        }
        return Err(format!("unexpected argument: {key}"));
    }
    Ok(map)
}

fn exit_for_validation(report: &FrameValidation) -> u8 {
    if report.unsupported > 0 {
        EXIT_UNSUPPORTED
    } else if report.rejected > 0 {
        EXIT_MALFORMED
    } else if report.conflicting > 0 || !report.coverage_complete {
        EXIT_INCOMPLETE
    } else {
        EXIT_OK
    }
}

fn fail_core(err: &CoreError) -> u8 {
    io_util::write_stderr_line(&err.to_string());
    match err {
        CoreError::Malformed(_) => EXIT_MALFORMED,
        CoreError::Unsupported(_) => EXIT_UNSUPPORTED,
        CoreError::Resource(_) => EXIT_RESOURCE,
    }
}

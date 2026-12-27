//! Entomatica Add-on Bus v2 client loop (named pipe / Unix socket or `--stdio`).

use crate::io_util::{self, MAX_JSON_FILE_BYTES};
use ento_zon_core::bus::BusSession;
use ento_zon_core::{CoreError, Ledger, PROTOCOL, codec};
use ento_zon_plan::compile_plan_json;
use ento_zon_select::{classify_json, recommend_json};
use ento_zon_store::{Retention, Store};
use ento_zon_validate::evaluate_eligibility_json;
#[cfg(unix)]
use interprocess::local_socket::GenericFilePath;
use interprocess::local_socket::{GenericNamespaced, Stream, prelude::*};
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_ADDON_ID: &str = "ento.zon";
const ADDON_MODE: &str = "hybrid";
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const PRUNE_INTERVAL_SECS: u64 = 86_400;
const TELEMETRY_TOPICS: [&str; 5] = [
    "telemetry.lifecycle",
    "telemetry.shape",
    "telemetry.model",
    "telemetry.usage",
    "telemetry.outcome",
];

#[derive(Clone)]
struct SharedStream(Arc<Stream>);

impl Read for SharedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(buf)
    }
}

impl Write for SharedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self.0).write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

pub struct AddonOptions {
    pub bus: Option<String>,
    pub stdio: bool,
    pub store_dir: Option<PathBuf>,
    pub retention: Option<Retention>,
}

struct Runtime {
    session: BusSession,
    ledger: Ledger,
    store: Store,
    next_id: u64,
    accepted: u64,
    dropped: u64,
    last_error: Option<String>,
    last_prune_secs: u64,
}

impl Runtime {
    fn next_req_id(&mut self) -> String {
        self.next_id = self.next_id.saturating_add(1);
        format!("ez-{}", self.next_id)
    }

    fn maybe_prune(&mut self) {
        let now = now_unix_secs();
        if now.saturating_sub(self.last_prune_secs) >= PRUNE_INTERVAL_SECS {
            if let Err(err) = self.store.prune_expired(now) {
                self.last_error = Some(err.to_string());
            }
            self.last_prune_secs = now;
        }
    }
}

pub fn run_addon(opts: AddonOptions) -> Result<(), CoreError> {
    let addon_id = std::env::var("ENTOMATICA_ADDON_ID")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_ADDON_ID.to_owned());
    let env_token = std::env::var("ENTOMATICA_ADDON_TOKEN").ok();
    let env_bus = std::env::var("ENTOMATICA_ADDON_BUS")
        .ok()
        .filter(|s| !s.is_empty());
    let env_data_dir = std::env::var("ENTOMATICA_ADDON_DATA_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    if opts.stdio {
        let token = env_token.unwrap_or_default();
        let stdin = io::stdin();
        let stdout = io::stdout();
        let mut reader = BufReader::new(stdin.lock());
        let mut writer = stdout.lock();
        return run_transport(
            &addon_id,
            &token,
            opts.store_dir.or(env_data_dir),
            opts.retention,
            &mut reader,
            &mut writer,
        );
    }

    let bus_arg = opts
        .bus
        .or(env_bus)
        .ok_or_else(|| CoreError::Malformed("addon requires --bus <endpoint> or --stdio".to_owned()))?;
    let (endpoint, token) = resolve_bus_target(&bus_arg, env_token.as_deref())?;
    let stream = connect_bus(&endpoint)?;
    let _ = stream.set_recv_timeout(Some(HANDSHAKE_TIMEOUT));
    let _ = stream.set_send_timeout(Some(HANDSHAKE_TIMEOUT));

    let shared = SharedStream(Arc::new(stream));
    let mut reader = BufReader::new(shared.clone());
    let mut writer = shared.clone();

    run_handshake_and_loop(
        &addon_id,
        &token,
        opts.store_dir.or(env_data_dir),
        opts.retention,
        &shared.0,
        &mut reader,
        &mut writer,
    )
}

fn run_transport(
    addon_id: &str,
    token: &str,
    store_dir: Option<PathBuf>,
    retention: Option<Retention>,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    let mut session = BusSession::new(addon_id, env!("CARGO_PKG_VERSION"), ADDON_MODE, token);
    let hello = session.hello_request("h1");
    io_util::write_frame(writer, &hello)?;

    let Some(raw_reply) = io_util::read_frame_bounded(reader)? else {
        return Ok(());
    };
    let reply = codec::decode_frame_no_dups(&raw_reply)?;
    let ack = session.on_hello_reply(&reply)?;

    let mut runtime = init_runtime(session, store_dir, retention, &ack)?;
    subscribe_granted(&mut runtime, &ack.boards, writer)?;
    event_loop(&mut runtime, reader, writer)
}

fn run_handshake_and_loop(
    addon_id: &str,
    token: &str,
    store_dir: Option<PathBuf>,
    retention: Option<Retention>,
    raw_stream: &Stream,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    let mut session = BusSession::new(addon_id, env!("CARGO_PKG_VERSION"), ADDON_MODE, token);
    let hello = session.hello_request("h1");
    io_util::write_frame(writer, &hello)?;

    let Some(raw_reply) = io_util::read_frame_bounded(reader)? else {
        return Err(CoreError::Resource("bus closed before hello reply".to_owned()));
    };
    let reply = codec::decode_frame_no_dups(&raw_reply)?;
    let ack = session.on_hello_reply(&reply)?;

    let _ = raw_stream.set_recv_timeout(None);
    let _ = raw_stream.set_send_timeout(None);

    let mut runtime = init_runtime(session, store_dir, retention, &ack)?;
    subscribe_granted(&mut runtime, &ack.boards, writer)?;
    event_loop(&mut runtime, reader, writer)
}

fn init_runtime(
    session: BusSession,
    store_dir: Option<PathBuf>,
    cli_retention: Option<Retention>,
    ack: &ento_zon_core::bus::HelloAck,
) -> Result<Runtime, CoreError> {
    let resolved_dir = store_dir.or_else(|| ack.data_dir.as_deref().map(PathBuf::from));
    let resolved_retention = match (resolved_dir.as_ref(), cli_retention, ack.retention.as_deref()) {
        (None, _, _) => Retention::Volatile,
        (Some(_), Some(r), _) => r,
        (Some(_), None, Some(s)) => Retention::parse(s).unwrap_or(Retention::Days30),
        (Some(_), None, None) => Retention::Days30,
    };
    let open_path = resolved_dir.unwrap_or_else(|| PathBuf::from("volatile"));
    let mut store = Store::open(&open_path, resolved_retention)?;
    let now = now_unix_secs();
    let last_error = store.prune_expired(now).err().map(|e| e.to_string());

    Ok(Runtime {
        session,
        ledger: Ledger::new(),
        store,
        next_id: 0,
        accepted: 0,
        dropped: 0,
        last_error,
        last_prune_secs: now,
    })
}

fn subscribe_granted(
    runtime: &mut Runtime,
    boards: &[Value],
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    let topics: Vec<&str> = TELEMETRY_TOPICS
        .iter()
        .copied()
        .filter(|cap| runtime.session.has_grant(cap))
        .collect();
    if topics.is_empty() {
        return Ok(());
    }

    if runtime.session.has_grant("board.multi") {
        let req_id = runtime.next_req_id();
        let req = runtime
            .session
            .subscribe_request(&req_id, "*", &topics, None)?;
        return io_util::write_frame(writer, &req);
    }

    for board in boards {
        let Some(board_id) = board.get("board_id").and_then(Value::as_str) else {
            continue;
        };
        let req_id = runtime.next_req_id();
        let req = runtime
            .session
            .subscribe_request(&req_id, board_id, &topics, None)?;
        io_util::write_frame(writer, &req)?;
    }
    Ok(())
}

fn event_loop(
    runtime: &mut Runtime,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    while let Some(raw_frame) = io_util::read_frame_bounded(reader)? {
        runtime.maybe_prune();

        let msg = match codec::decode_frame_no_dups(&raw_frame) {
            Ok(v) => v,
            Err(err) => {
                runtime.dropped = runtime.dropped.saturating_add(1);
                runtime.last_error = Some(err.to_string());
                continue;
            }
        };

        let Some(method) = msg.get("method").and_then(Value::as_str) else {
            if let Some(err_obj) = msg.get("error") {
                runtime.last_error = Some(err_obj.to_string());
            }
            continue;
        };

        let id = msg.get("id");
        let params = msg.get("params").unwrap_or(&Value::Null);

        match method {
            "health" => {
                if let Some(req_id) = id {
                    let reply = json!({
                        "id": req_id,
                        "result": {
                            "state": if runtime.session.is_active() { "active" } else { "paused" },
                            "lag": 0,
                            "accepted": runtime.accepted,
                            "dropped": runtime.dropped,
                            "last_error": runtime.last_error,
                        }
                    });
                    io_util::write_frame(writer, &reply)?;
                }
            }
            "shutdown" => {
                if let Some(req_id) = id {
                    let reply = json!({ "id": req_id, "result": {} });
                    io_util::write_frame(writer, &reply)?;
                }
                break;
            }
            "grants.changed" => {
                runtime.session.on_grants_changed(params);
                if !runtime.session.is_active() {
                    runtime.ledger.reset();
                }
                if params.get("reason").and_then(Value::as_str) == Some("revoked") {
                    runtime.session.mark_revoked();
                    break;
                }
            }
            "event" => {
                handle_event(runtime, &raw_frame, params, writer)?;
            }
            "request.advise" => {
                handle_request_advise(runtime, id, params, writer)?;
            }
            "request.optimize_plan" => {
                handle_request_optimize_plan(runtime, id, params, writer)?;
            }
            "ui.event" => {
                handle_ui_event(runtime, params, writer)?;
            }
            _ => {
                if let Some(req_id) = id {
                    let reply = reply_err(req_id, "unknown_method", "unsupported method");
                    io_util::write_frame(writer, &reply)?;
                }
            }
        }
    }
    Ok(())
}

fn handle_event(
    runtime: &mut Runtime,
    raw_frame: &[u8],
    params: &Value,
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    if !runtime.session.is_active() {
        runtime.dropped = runtime.dropped.saturating_add(1);
        return Ok(());
    }
    runtime.ledger.ingest_line(raw_frame);
    let board_id = params
        .get("board_id")
        .and_then(Value::as_str)
        .unwrap_or("default");
    if let Err(err) = runtime.store.append_event(board_id, params) {
        runtime.dropped = runtime.dropped.saturating_add(1);
        runtime.last_error = Some(err.to_string());
    } else {
        runtime.accepted = runtime.accepted.saturating_add(1);
    }

    if let (Some(stream), Some(seq)) = (
        params.get("stream").and_then(Value::as_str),
        params.get("seq").and_then(Value::as_u64),
    ) {
        let req_id = runtime.next_req_id();
        if let Ok(ack) = runtime.session.ack_request(&req_id, stream, seq) {
            io_util::write_frame(writer, &ack)?;
        }
    }
    Ok(())
}

fn handle_request_advise(
    runtime: &mut Runtime,
    id: Option<&Value>,
    params: &Value,
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    if !runtime.session.is_active() || !runtime.session.has_grant("action.advise") {
        if let Some(req_id) = id {
            io_util::write_frame(
                writer,
                &reply_err(req_id, "denied", "action.advise not granted"),
            )?;
        }
        return Ok(());
    }

    let request_id = params.get("request_id").and_then(Value::as_str);
    let board_id = params
        .get("board_id")
        .and_then(Value::as_str)
        .unwrap_or("default");
    let features = params.get("features").unwrap_or(&Value::Null);
    let evidence = params
        .get("evidence")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let policy = params.get("policy").cloned().unwrap_or_else(|| json!({}));

    let rubric = classify_json(features).ok();
    let eligibility = params
        .get("cohort")
        .and_then(|c| evaluate_eligibility_json(c, None).ok());

    let mut decision = match recommend_json(features, &evidence, &policy) {
        Ok(val) => val,
        Err(err) => json!({
            "status": "abstain",
            "recommended": null,
            "reasons": ["sparse"],
            "detail": err.to_string(),
        }),
    };
    if let Some(obj) = decision.as_object_mut() {
        if let Some(r) = rubric {
            obj.insert("rubric".to_owned(), r);
        }
        if let Some(e) = eligibility {
            obj.insert("eligibility".to_owned(), e);
        }
    }

    let out_id = runtime.next_req_id();
    let publish = runtime.session.advice_publish_request(
        &out_id,
        request_id,
        board_id,
        json!("composer"),
        decision,
    );
    match publish {
        Ok(req) => {
            io_util::write_frame(writer, &req)?;
            if let Some(req_id) = id {
                io_util::write_frame(
                    writer,
                    &json!({ "id": req_id, "result": { "published": true } }),
                )?;
            }
        }
        Err(err) => {
            runtime.last_error = Some(err.to_string());
            if let Some(req_id) = id {
                io_util::write_frame(writer, &reply_err(req_id, "denied", &err.to_string()))?;
            }
        }
    }
    Ok(())
}

fn handle_request_optimize_plan(
    runtime: &mut Runtime,
    id: Option<&Value>,
    params: &Value,
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    if !runtime.session.is_active() || !runtime.session.has_grant("action.propose_plan") {
        if let Some(req_id) = id {
            io_util::write_frame(
                writer,
                &reply_err(req_id, "denied", "action.propose_plan not granted"),
            )?;
        }
        return Ok(());
    }

    let request_id = params
        .get("request_id")
        .and_then(Value::as_str)
        .unwrap_or("plan-req");
    let board_id = params
        .get("board_id")
        .and_then(Value::as_str)
        .unwrap_or("default");
    let draft_rev = params
        .get("draft_rev")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    let draft = params.get("draft_structure").unwrap_or(params);
    let evidence = params.get("evidence").unwrap_or(&Value::Null);

    let compiled = match compile_plan_json(draft, evidence) {
        Ok(c) => c,
        Err(err) => {
            runtime.last_error = Some(err.to_string());
            if let Some(req_id) = id {
                io_util::write_frame(
                    writer,
                    &reply_err(req_id, "invalid_request", &err.to_string()),
                )?;
            }
            return Ok(());
        }
    };

    let plan_v2 = compiled
        .get("plan_v2")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let rationale = compiled
        .get("rationale_sidecar")
        .cloned()
        .unwrap_or_else(|| json!({ "held_until_g6": true }));

    let out_id = runtime.next_req_id();
    let propose = runtime.session.plan_propose_request(
        &out_id,
        request_id,
        board_id,
        draft_rev,
        plan_v2,
        rationale,
    );
    match propose {
        Ok(req) => {
            io_util::write_frame(writer, &req)?;
            if let Some(req_id) = id {
                io_util::write_frame(
                    writer,
                    &json!({ "id": req_id, "result": { "proposed": true } }),
                )?;
            }
        }
        Err(err) => {
            runtime.last_error = Some(err.to_string());
            if let Some(req_id) = id {
                io_util::write_frame(writer, &reply_err(req_id, "denied", &err.to_string()))?;
            }
        }
    }
    Ok(())
}

fn handle_ui_event(
    runtime: &mut Runtime,
    params: &Value,
    writer: &mut impl Write,
) -> Result<(), CoreError> {
    let event = params.get("event").and_then(Value::as_str).unwrap_or("");
    let payload = params.get("payload").unwrap_or(&Value::Null);

    match event {
        "refresh" => {
            if runtime.session.is_active() && runtime.session.has_grant("ui.panel") {
                let summary = runtime.ledger.summarize();
                let validation = runtime.ledger.validate_report();
                let out_id = runtime.next_req_id();
                let msg = json!({
                    "type": "snapshot",
                    "summary": summary,
                    "validation": validation,
                    "retention": runtime.store.retention().as_str(),
                });
                if let Ok(req) = runtime
                    .session
                    .ui_panel_post_request(&out_id, "dashboard", msg)
                {
                    io_util::write_frame(writer, &req)?;
                }
            }
        }
        "verdict" => {
            let confirmed = payload
                .get("user_confirmed")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if confirmed && runtime.session.has_grant("action.record_verdict") {
                let board_id = payload
                    .get("board_id")
                    .and_then(Value::as_str)
                    .unwrap_or("default");
                let Some(task_id) = payload.get("task_id").and_then(Value::as_u64) else {
                    return Ok(());
                };
                let Some(verdict) = payload.get("verdict").and_then(Value::as_str) else {
                    return Ok(());
                };
                let tag = payload.get("tag").and_then(Value::as_str);
                let out_id = runtime.next_req_id();
                if let Ok(req) = runtime.session.verdict_record_request(
                    &out_id, board_id, task_id, verdict, tag, true,
                ) {
                    io_util::write_frame(writer, &req)?;
                }
            }
        }
        "purge" => {
            if let Err(err) = runtime.store.purge() {
                runtime.last_error = Some(err.to_string());
            } else {
                runtime.ledger.reset();
            }
            if runtime.session.is_active() && runtime.session.has_grant("ui.panel") {
                let out_id = runtime.next_req_id();
                let msg = json!({
                    "type": "purged",
                    "summary": runtime.ledger.summarize(),
                    "validation": runtime.ledger.validate_report(),
                });
                if let Ok(req) = runtime
                    .session
                    .ui_panel_post_request(&out_id, "dashboard", msg)
                {
                    io_util::write_frame(writer, &req)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn resolve_bus_target(bus_arg: &str, env_token: Option<&str>) -> Result<(String, String), CoreError> {
    let candidate = Path::new(bus_arg);
    if bus_arg.ends_with(".json") || candidate.exists() {
        let bytes = io_util::read_regular_file(candidate, MAX_JSON_FILE_BYTES)?;
        let info = io_util::parse_json_file(&bytes)?;
        let version = info.get("v").and_then(Value::as_u64).unwrap_or(0);
        if version != u64::from(PROTOCOL) {
            return Err(CoreError::Unsupported(format!(
                "unsupported bus protocol version: {version}"
            )));
        }
        let endpoint = info
            .get("endpoint")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::Malformed("bus.json missing endpoint".to_owned()))?
            .to_owned();
        let token = env_token
            .filter(|s| !s.is_empty())
            .or_else(|| info.get("token").and_then(Value::as_str).filter(|s| !s.is_empty()))
            .ok_or_else(|| CoreError::Malformed("bus.json missing token".to_owned()))?
            .to_owned();
        return Ok((endpoint, token));
    }

    let token = env_token
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            CoreError::Malformed("missing ENTOMATICA_ADDON_TOKEN for raw bus endpoint".to_owned())
        })?
        .to_owned();
    Ok((bus_arg.to_owned(), token))
}

fn connect_bus(endpoint: &str) -> Result<Stream, CoreError> {
    #[cfg(unix)]
    if endpoint.starts_with('/') {
        let name = Path::new(endpoint)
            .to_fs_name::<GenericFilePath>()
            .map_err(|e| CoreError::Resource(format!("invalid unix socket path: {e}")))?;
        return Stream::connect(name)
            .map_err(|e| CoreError::Resource(format!("unix socket connect failed: {e}")));
    }

    let pipe_name = strip_windows_pipe_prefix(endpoint);
    let name = pipe_name
        .to_ns_name::<GenericNamespaced>()
        .map_err(|e| CoreError::Resource(format!("invalid pipe name: {e}")))?;
    Stream::connect(name)
        .map_err(|e| CoreError::Resource(format!("named pipe connect failed: {e}")))
}

fn strip_windows_pipe_prefix(endpoint: &str) -> &str {
    if let Some(rest) = endpoint.strip_prefix(r"\\.\pipe\") {
        rest
    } else if let Some(rest) = endpoint.strip_prefix(r"\\?\pipe\") {
        rest
    } else {
        endpoint
    }
}

fn reply_err(id: &Value, code: &str, detail: &str) -> Value {
    json!({
        "id": id,
        "error": {
            "code": code,
            "retryable": false,
            "detail": detail,
        }
    })
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

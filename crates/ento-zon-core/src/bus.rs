//! Entomatica Add-on Protocol v2 client state machine and typed request builders.

use crate::types::{CoreError, MAX_COUNT, PROTOCOL};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const HEX: &[u8; 16] = b"0123456789abcdef";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionState {
    Init,
    HelloSent,
    Active,
    Revoked,
}

#[must_use]
pub(crate) const fn can_send_request(state: SessionState) -> bool {
    matches!(state, SessionState::Active)
}

#[must_use]
pub(crate) const fn can_transition_on_hello_reply(state: SessionState, protocol: u8) -> bool {
    matches!(state, SessionState::HelloSent) && protocol == PROTOCOL
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HelloAck {
    pub protocol: u8,
    pub grant_epoch: u64,
    pub effective_grants: Vec<String>,
    pub data_dir: Option<String>,
    pub retention: Option<String>,
    pub boards: Vec<Value>,
}

pub struct BusSession {
    addon_id: String,
    version: String,
    mode: String,
    token: String,
    expected_nonce: Option<String>,
    state: SessionState,
    grant_epoch: u64,
    effective_grants: BTreeSet<String>,
}

impl BusSession {
    pub fn new(
        addon_id: impl Into<String>,
        version: impl Into<String>,
        mode: impl Into<String>,
        token: impl Into<String>,
    ) -> Self {
        Self {
            addon_id: addon_id.into(),
            version: version.into(),
            mode: mode.into(),
            token: token.into(),
            expected_nonce: None,
            state: SessionState::Init,
            grant_epoch: 0,
            effective_grants: BTreeSet::new(),
        }
    }

    pub fn hello_request(&mut self, id: &str) -> Value {
        let nonce = derive_nonce(&self.addon_id, &self.version, id);
        if self.state != SessionState::Revoked {
            self.expected_nonce = Some(nonce.clone());
            self.state = SessionState::HelloSent;
        }
        json!({
            "id": id,
            "method": "hello",
            "params": {
                "protocol": PROTOCOL,
                "token": self.token,
                "addon_id": self.addon_id,
                "version": self.version,
                "mode": self.mode,
                "nonce": nonce,
            }
        })
    }

    pub fn on_hello_reply(&mut self, msg: &Value) -> Result<HelloAck, CoreError> {
        if self.state != SessionState::HelloSent {
            return Err(CoreError::Resource("unexpected_hello_reply".to_owned()));
        }
        if let Some(err) = msg.get("error")
            && !err.is_null()
        {
            let code = err
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("hello_error");
            if code == "unsupported_version" {
                return Err(CoreError::Unsupported(code.to_owned()));
            }
            if code == "revoked" {
                self.mark_revoked();
            }
            return Err(CoreError::Malformed(code.to_owned()));
        }
        let result = msg.get("result").unwrap_or(msg);
        let protocol_u64 = result
            .get("protocol")
            .and_then(Value::as_u64)
            .ok_or_else(|| CoreError::Malformed("missing_protocol".to_owned()))?;
        let protocol = u8::try_from(protocol_u64)
            .map_err(|_| CoreError::Unsupported("unsupported_protocol".to_owned()))?;
        if !can_transition_on_hello_reply(self.state, protocol) {
            return Err(CoreError::Unsupported("unsupported_protocol".to_owned()));
        }
        if let Some(reply_nonce) = result.get("nonce")
            && !reply_nonce.is_null()
            && reply_nonce.as_str() != self.expected_nonce.as_deref()
        {
            return Err(CoreError::Malformed("nonce_mismatch".to_owned()));
        }
        let grant_epoch = result
            .get("grant_epoch")
            .and_then(Value::as_u64)
            .ok_or_else(|| CoreError::Malformed("missing_grant_epoch".to_owned()))?;
        if grant_epoch > MAX_COUNT {
            return Err(CoreError::Malformed("grant_epoch_out_of_range".to_owned()));
        }
        let raw_grants = result
            .get("effective_grants")
            .and_then(Value::as_array)
            .ok_or_else(|| CoreError::Malformed("missing_effective_grants".to_owned()))?;
        let mut effective_grants = Vec::with_capacity(raw_grants.len());
        for entry in raw_grants {
            let cap = entry
                .as_str()
                .ok_or_else(|| CoreError::Malformed("invalid_grant_entry".to_owned()))?;
            effective_grants.push(cap.to_owned());
        }
        let data_dir = result
            .get("data_dir")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let retention = result
            .get("retention")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let boards = result
            .get("boards")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        self.grant_epoch = grant_epoch;
        self.effective_grants = effective_grants.iter().cloned().collect();
        self.state = SessionState::Active;

        Ok(HelloAck {
            protocol,
            grant_epoch,
            effective_grants,
            data_dir,
            retention,
            boards,
        })
    }

    pub fn on_grants_changed(&mut self, params: &Value) {
        if params.get("reason").and_then(Value::as_str) == Some("revoked") {
            self.mark_revoked();
            return;
        }
        if self.state == SessionState::Revoked {
            return;
        }
        let Some(epoch) = params.get("grant_epoch").and_then(Value::as_u64) else {
            self.effective_grants.clear();
            return;
        };
        if epoch < self.grant_epoch || epoch > MAX_COUNT {
            return;
        }
        self.grant_epoch = epoch;
        self.effective_grants.clear();
        if let Some(grants) = params.get("effective_grants").and_then(Value::as_array) {
            for entry in grants {
                if let Some(cap) = entry.as_str() {
                    self.effective_grants.insert(cap.to_owned());
                }
            }
        }
    }

    pub fn mark_revoked(&mut self) {
        self.state = SessionState::Revoked;
        self.effective_grants.clear();
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        can_send_request(self.state)
    }

    #[must_use]
    pub fn grant_epoch(&self) -> u64 {
        self.grant_epoch
    }

    #[must_use]
    pub fn has_grant(&self, cap: &str) -> bool {
        self.is_active() && self.effective_grants.contains(cap)
    }

    pub fn subscribe_request(
        &self,
        id: &str,
        board_id: &str,
        topics: &[&str],
        cursor: Option<&str>,
    ) -> Result<Value, CoreError> {
        self.ensure_active()?;
        if board_id.is_empty() || topics.is_empty() {
            return Err(CoreError::Malformed("invalid_subscribe".to_owned()));
        }
        if board_id == "*" {
            self.require_grant("board.multi")?;
        }
        for topic in topics {
            self.require_grant(topic)?;
        }
        let mut params = Map::new();
        params.insert("board_id".to_owned(), Value::from(board_id));
        params.insert(
            "topics".to_owned(),
            Value::Array(topics.iter().map(|t| Value::from(*t)).collect()),
        );
        if let Some(cur) = cursor {
            params.insert("cursor".to_owned(), Value::from(cur));
        }
        Ok(json!({ "id": id, "method": "subscribe", "params": params }))
    }

    /// Asks for one page of a board's records. `page` is the token the previous page returned.
    pub fn snapshot_request(
        &self,
        id: &str,
        board_id: &str,
        topic: &str,
        page: Option<&str>,
    ) -> Result<Value, CoreError> {
        self.require_grant(topic)?;
        if board_id.is_empty() {
            return Err(CoreError::Malformed("missing_board_id".to_owned()));
        }
        Ok(json!({
            "id": id,
            "method": "snapshot",
            "params": { "board_id": board_id, "topic": topic, "page": page, "limit": 200 }
        }))
    }

    pub fn ack_request(&self, id: &str, stream: &str, seq: u64) -> Result<Value, CoreError> {
        self.ensure_active()?;
        if stream.is_empty() || seq > MAX_COUNT {
            return Err(CoreError::Malformed("invalid_ack".to_owned()));
        }
        Ok(json!({
            "id": id,
            "method": "ack",
            "params": {
                "stream": stream,
                "seq": seq,
            }
        }))
    }

    pub fn advice_publish_request(
        &self,
        id: &str,
        request_id: Option<&str>,
        board_id: &str,
        target: Value,
        decision: Value,
    ) -> Result<Value, CoreError> {
        self.require_grant("action.advise")?;
        if board_id.is_empty() {
            return Err(CoreError::Malformed("missing_board_id".to_owned()));
        }
        let mut params = Map::new();
        if let Some(req_id) = request_id {
            params.insert("request_id".to_owned(), Value::from(req_id));
        }
        params.insert("board_id".to_owned(), Value::from(board_id));
        params.insert("target".to_owned(), target);
        params.insert("decision".to_owned(), decision);
        Ok(json!({ "id": id, "method": "advice.publish", "params": params }))
    }

    pub fn plan_propose_request(
        &self,
        id: &str,
        request_id: &str,
        board_id: &str,
        draft_rev: u64,
        plan_v2: Value,
        rationale_sidecar: Value,
    ) -> Result<Value, CoreError> {
        self.require_grant("action.propose_plan")?;
        if request_id.is_empty() || board_id.is_empty() || draft_rev > MAX_COUNT {
            return Err(CoreError::Malformed("invalid_plan_propose".to_owned()));
        }
        Ok(json!({
            "id": id,
            "method": "plan.propose",
            "params": {
                "request_id": request_id,
                "board_id": board_id,
                "draft_rev": draft_rev,
                "plan_v2": plan_v2,
                "rationale_sidecar": rationale_sidecar,
            }
        }))
    }

    pub fn verdict_record_request(
        &self,
        id: &str,
        board_id: &str,
        task_id: u64,
        verdict: &str,
        tag: Option<&str>,
        user_confirmed: bool,
    ) -> Result<Value, CoreError> {
        self.require_grant("action.record_verdict")?;
        if !user_confirmed {
            return Err(CoreError::Malformed("user_confirmation_required".to_owned()));
        }
        if board_id.is_empty() || task_id > MAX_COUNT {
            return Err(CoreError::Malformed("invalid_verdict_target".to_owned()));
        }
        if !matches!(verdict, "pass" | "partial" | "rejected" | "withdrawn") {
            return Err(CoreError::Malformed("invalid_verdict".to_owned()));
        }
        if let Some(t) = tag
            && !matches!(
                t,
                "clarification"
                    | "scope_change"
                    | "correction"
                    | "approval"
                    | "capacity"
                    | "environment"
                    | "other"
                    | "unknown"
            )
        {
            return Err(CoreError::Malformed("invalid_tag".to_owned()));
        }
        let mut params = Map::new();
        params.insert("board_id".to_owned(), Value::from(board_id));
        params.insert("task_id".to_owned(), Value::from(task_id));
        params.insert("verdict".to_owned(), Value::from(verdict));
        if let Some(t) = tag {
            params.insert("tag".to_owned(), Value::from(t));
        }
        params.insert("user_confirmed".to_owned(), Value::Bool(true));
        Ok(json!({ "id": id, "method": "verdict.record", "params": params }))
    }

    pub fn ui_slot_update_request(
        &self,
        id: &str,
        slot_id: &str,
        descriptor: Value,
    ) -> Result<Value, CoreError> {
        self.require_grant("ui.slots")?;
        if slot_id.is_empty() {
            return Err(CoreError::Malformed("missing_slot_id".to_owned()));
        }
        Ok(json!({
            "id": id,
            "method": "ui.slot.update",
            "params": {
                "slot_id": slot_id,
                "descriptor": descriptor,
            }
        }))
    }

    pub fn ui_panel_post_request(
        &self,
        id: &str,
        panel_id: &str,
        message: Value,
    ) -> Result<Value, CoreError> {
        self.require_grant("ui.panel")?;
        if panel_id.is_empty() {
            return Err(CoreError::Malformed("missing_panel_id".to_owned()));
        }
        Ok(json!({
            "id": id,
            "method": "ui.panel.post",
            "params": {
                "panel_id": panel_id,
                "message": message,
            }
        }))
    }

    fn ensure_active(&self) -> Result<(), CoreError> {
        if !self.is_active() {
            return Err(CoreError::Resource("session_not_active".to_owned()));
        }
        Ok(())
    }

    fn require_grant(&self, cap: &str) -> Result<(), CoreError> {
        self.ensure_active()?;
        if !self.effective_grants.contains(cap) {
            return Err(CoreError::Resource(format!("missing_grant:{cap}")));
        }
        Ok(())
    }
}

fn derive_nonce(addon_id: &str, version: &str, id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(addon_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(version.as_bytes());
    hasher.update(b"\0");
    hasher.update(id.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(16);
    for byte in &digest[..8] {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn state_from_tag(tag: u8) -> SessionState {
        match tag % 4 {
            0 => SessionState::Init,
            1 => SessionState::HelloSent,
            2 => SessionState::Active,
            _ => SessionState::Revoked,
        }
    }

    #[kani::proof]
    fn bus_state_machine_gates_mutations() {
        let state = state_from_tag(kani::any());
        let proto: u8 = kani::any();

        assert_eq!(can_send_request(state), state == SessionState::Active);
        assert!(!can_send_request(SessionState::Init));
        assert!(!can_send_request(SessionState::HelloSent));
        assert!(!can_send_request(SessionState::Revoked));

        assert_eq!(
            can_transition_on_hello_reply(state, proto),
            state == SessionState::HelloSent && proto == PROTOCOL
        );
        assert!(!can_transition_on_hello_reply(SessionState::Revoked, proto));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_lifecycle_enforces_hello_grants_and_revoke() -> Result<(), Box<dyn std::error::Error>> {
        let mut session = BusSession::new("ento.zon", "0.1.0", "hybrid", "tok-test");
        assert!(!session.is_active());
        assert!(session.subscribe_request("s1", "b1", &["telemetry.lifecycle"], None).is_err());
        assert!(session.ack_request("a1", "s1", 1).is_err());

        let hello = session.hello_request("h1");
        let nonce = hello["params"]["nonce"].as_str().ok_or("missing nonce")?;

        let bad_proto = json!({
            "id": "h1",
            "result": {
                "protocol": 1,
                "nonce": nonce,
                "grant_epoch": 1,
                "effective_grants": ["telemetry.lifecycle"]
            }
        });
        assert!(matches!(session.on_hello_reply(&bad_proto), Err(CoreError::Unsupported(_))));
        assert!(!session.is_active());

        let ok_reply = json!({
            "id": "h1",
            "result": {
                "protocol": 2,
                "nonce": nonce,
                "grant_epoch": 3,
                "effective_grants": [
                    "telemetry.lifecycle",
                    "action.advise",
                    "action.propose_plan",
                    "action.record_verdict",
                    "ui.slots",
                    "ui.panel"
                ],
                "data_dir": "data",
                "retention": "30d",
                "boards": []
            }
        });
        let ack = session.on_hello_reply(&ok_reply)?;
        assert_eq!(ack.protocol, 2);
        assert_eq!(ack.grant_epoch, 3);
        assert!(session.is_active());
        assert!(session.has_grant("telemetry.lifecycle"));
        assert!(session.subscribe_request("s1", "*", &["telemetry.lifecycle"], None).is_err());
        assert!(session.subscribe_request("s1", "b1", &["telemetry.lifecycle"], None).is_ok());
        assert!(session.verdict_record_request("v1", "b1", 1, "pass", None, false).is_err());
        assert!(session.verdict_record_request("v2", "b1", 1, "pass", Some("correction"), true).is_ok());
        assert!(session.advice_publish_request("ad1", Some("req1"), "b1", json!("composer"), json!({})).is_ok());
        assert!(session.plan_propose_request("p1", "req2", "b1", 1, json!({"v": 2}), json!({})).is_ok());
        assert!(session.ui_slot_update_request("u1", "status-pill", json!({"kind": "pill"})).is_ok());
        assert!(session.ui_panel_post_request("up1", "dashboard", json!({"type": "sync"})).is_ok());

        session.on_grants_changed(&json!({
            "grant_epoch": 4,
            "effective_grants": ["telemetry.lifecycle"],
            "reason": "updated"
        }));
        assert_eq!(session.grant_epoch(), 4);
        assert!(!session.has_grant("action.advise"));
        assert!(session.advice_publish_request("ad2", None, "b1", json!("composer"), json!({})).is_err());

        session.on_grants_changed(&json!({
            "grant_epoch": 5,
            "effective_grants": [],
            "reason": "revoked"
        }));
        assert!(!session.is_active());
        assert!(session.subscribe_request("s2", "b1", &["telemetry.lifecycle"], None).is_err());
        let _ = session.hello_request("h2");
        assert!(!session.is_active());
        Ok(())
    }
}

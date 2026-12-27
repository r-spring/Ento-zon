//! Core protocol constants, error types, and Tier-1 telemetry schema definitions.

use serde::{Deserialize, Serialize};
use std::fmt;

pub const PROTOCOL: u8 = 2;
pub const MAX_FRAME_BYTES: usize = 262_144;
pub const MAX_NESTING_DEPTH: usize = 24;
pub const MAX_COUNT: u64 = (1u64 << 53) - 1;
pub(crate) const MAX_SIGNED: i64 = (1i64 << 53) - 1;
pub(crate) const MIN_SIGNED: i64 = -MAX_SIGNED;

const _: () = assert!(PROTOCOL == 2);
const _: () = assert!(MAX_FRAME_BYTES == 262_144);
const _: () = assert!(MAX_NESTING_DEPTH == 24);
const _: () = assert!(MAX_COUNT == 9_007_199_254_740_991);
const _: () = assert!(MAX_SIGNED == 9_007_199_254_740_991);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CoreError {
    Malformed(String),
    Unsupported(String),
    Resource(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(msg) => write!(f, "malformed: {msg}"),
            Self::Unsupported(msg) => write!(f, "unsupported: {msg}"),
            Self::Resource(msg) => write!(f, "resource: {msg}"),
        }
    }
}

impl std::error::Error for CoreError {}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Metric {
    pub value: Option<u64>,
    pub unit: String,
    pub method: String,
    #[serde(default, alias = "missing_reason")]
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Queued,
    Starting,
    Running,
    Review,
    Failed,
    Done,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Unreviewed,
    Pass,
    PassAfterRework,
    Partial,
    Rejected,
    Withdrawn,
}

impl Verdict {
    #[must_use]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Unreviewed => "unreviewed",
            Self::Pass => "pass",
            Self::PassAfterRework => "pass_after_rework",
            Self::Partial => "partial",
            Self::Rejected => "rejected",
            Self::Withdrawn => "withdrawn",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
    Ultra,
    Persistent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Standalone,
    Delegated,
    Coordinator,
    Integration,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterruptionClass {
    None,
    User,
    Capacity,
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    None,
    Check,
    User,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct FrameValidation {
    pub frames: u64,
    pub accepted: u64,
    pub rejected: u64,
    pub duplicates: u64,
    pub amendments: u64,
    pub stale: u64,
    pub held: u64,
    pub conflicting: u64,
    pub unsupported: u64,
    pub coverage_complete: bool,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub fixture: Option<String>,
    pub frames: u64,
    pub unique_events: u64,
    pub duplicates: u64,
    pub amendments: u64,
    pub unique_calls: u64,
    pub input: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub output: Option<u64>,
    pub total: Option<u64>,
    pub fresh: Option<u64>,
    pub reasoning: Option<u64>,
    pub non_reasoning_output: Option<u64>,
    pub reasoning_ms: Option<u64>,
    pub served_effort: Option<String>,
    pub task_elapsed_ms: Option<u64>,
    pub verdict: Option<String>,
    pub check_pass_count: u64,
    pub eligible_for_live_selection: bool,
    pub validation: FrameValidation,
}

//! Pure zero-I/O core for Ento-zon: types, strict NDJSON codec, ledger reducer,
//! and Entomatica Add-on Protocol v2 client state machine.

pub mod bus;
pub mod codec;
pub mod ledger;
pub mod types;

#[cfg(verus_keep_ghost)]
pub mod verus_specs;

pub use ledger::{Ledger, Report};
pub use types::{
    CoreError, Effort, EvidenceKind, FrameValidation, InterruptionClass, MAX_COUNT,
    MAX_FRAME_BYTES, MAX_NESTING_DEPTH, Metric, PROTOCOL, Role, Summary, TaskState, Verdict,
};

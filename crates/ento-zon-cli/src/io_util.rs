//! Safe bounded I/O helpers for standalone CLI and Bus v2 modes.

use ento_zon_core::{CoreError, MAX_FRAME_BYTES, codec};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{self, BufRead, Read, Write};
use std::path::Path;

pub const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_JSON_FILE_BYTES: u64 = 8 * 1024 * 1024;

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

/// Reads a regular file after rejecting symlinks, Windows reparse points, and non-files.
pub fn read_regular_file(path: &Path, max_bytes: u64) -> Result<Vec<u8>, CoreError> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| CoreError::Resource(format!("cannot inspect input file: {e}")))?;
    if meta.file_type().is_symlink() {
        return Err(CoreError::Resource(
            "refusing to read symlink input".to_owned(),
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(CoreError::Resource(
                "refusing to read reparse point input".to_owned(),
            ));
        }
    }
    if !meta.file_type().is_file() {
        return Err(CoreError::Resource(
            "input path is not a regular file".to_owned(),
        ));
    }
    if meta.len() > max_bytes {
        return Err(CoreError::Resource(format!(
            "input file exceeds {max_bytes} byte limit"
        )));
    }

    let file = File::open(path)
        .map_err(|e| CoreError::Resource(format!("cannot open input file: {e}")))?;
    let mut buf = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| CoreError::Resource(format!("cannot read input file: {e}")))?;
    if u64::try_from(buf.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(CoreError::Resource(format!(
            "input file exceeds {max_bytes} byte limit"
        )));
    }
    Ok(buf)
}

/// Reads stdin up to `max_bytes`.
pub fn read_stdin_bounded(max_bytes: u64) -> Result<Vec<u8>, CoreError> {
    let stdin = io::stdin();
    let mut lock = stdin.lock();
    let mut buf = Vec::new();
    lock.by_ref()
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| CoreError::Resource(format!("cannot read stdin: {e}")))?;
    if u64::try_from(buf.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(CoreError::Resource(format!(
            "stdin exceeds {max_bytes} byte limit"
        )));
    }
    Ok(buf)
}

/// Parses a standalone JSON config or fixture file (may be pretty-printed across multiple lines).
/// Single-line Bus v2 and NDJSON wire frames use `codec::decode_frame_no_dups` directly.
pub fn parse_json_file(bytes: &[u8]) -> Result<Value, CoreError> {
    if bytes.len() > usize::try_from(MAX_JSON_FILE_BYTES).unwrap_or(usize::MAX) {
        return Err(CoreError::Resource("JSON file exceeds byte limit".to_owned()));
    }
    serde_json::from_slice(bytes)
        .map_err(|e| CoreError::Malformed(format!("invalid JSON file: {e}")))
}

/// Reads one newline-delimited protocol frame enforcing `MAX_FRAME_BYTES` while reading.
pub fn read_frame_bounded(reader: &mut impl BufRead) -> Result<Option<Vec<u8>>, CoreError> {
    let mut buf = Vec::new();
    loop {
        let available = reader
            .fill_buf()
            .map_err(|e| CoreError::Resource(format!("frame read failed: {e}")))?;
        if available.is_empty() {
            return if buf.is_empty() {
                Ok(None)
            } else {
                Err(CoreError::Malformed(
                    "truncated frame missing trailing newline".to_owned(),
                ))
            };
        }
        let nl_pos = available.iter().position(|&b| b == b'\n');
        let take = nl_pos.map_or(available.len(), |idx| idx.saturating_add(1));
        if buf.len().saturating_add(take) > MAX_FRAME_BYTES {
            return Err(CoreError::Resource(
                "frame exceeds maximum protocol size".to_owned(),
            ));
        }
        let Some(slice) = available.get(..take) else {
            return Err(CoreError::Resource("frame buffer slice error".to_owned()));
        };
        buf.extend_from_slice(slice);
        reader.consume(take);
        if nl_pos.is_some() {
            return Ok(Some(buf));
        }
    }
}

pub fn write_frame(writer: &mut impl Write, val: &Value) -> Result<(), CoreError> {
    let frame = codec::encode_frame(val)?;
    writer
        .write_all(&frame)
        .map_err(|e| CoreError::Resource(format!("frame write failed: {e}")))?;
    writer
        .flush()
        .map_err(|e| CoreError::Resource(format!("frame flush failed: {e}")))?;
    Ok(())
}

pub fn write_json_stdout(val: &Value) -> Result<(), CoreError> {
    let out = io::stdout();
    let mut lock = out.lock();
    let mut bytes = serde_json::to_vec(val)
        .map_err(|e| CoreError::Malformed(format!("json encode failed: {e}")))?;
    bytes.push(b'\n');
    lock.write_all(&bytes)
        .map_err(|e| CoreError::Resource(format!("stdout write failed: {e}")))?;
    lock.flush()
        .map_err(|e| CoreError::Resource(format!("stdout flush failed: {e}")))?;
    Ok(())
}

pub fn write_stderr_line(msg: &str) {
    let err = io::stderr();
    let mut lock = err.lock();
    let _ = writeln!(lock, "{msg}");
    let _ = lock.flush();
}

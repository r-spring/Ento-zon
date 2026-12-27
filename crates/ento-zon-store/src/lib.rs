//! Private per-board event store for Ento-zon.
//!
//! Shortcut: NDJSON per-board segments instead of SQLite, upgrade when cross-query indexing needs SQLite.

use ento_zon_core::CoreError;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SECS_PER_DAY: u64 = 86_400;
const MAX_BOARD_ID_LEN: usize = 128;
const MAX_STORED_LINE_BYTES: usize = 512 * 1024;
const BOARDS_DIR: &str = "boards";
const JSONL_EXT: &str = "jsonl";

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

/// Retention window controlling whether events stay in memory or persist on disk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Retention {
    Volatile,
    Days7,
    Days30,
    Days90,
    Keep,
}

impl Retention {
    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "volatile" => Ok(Self::Volatile),
            "7d" => Ok(Self::Days7),
            "30d" => Ok(Self::Days30),
            "90d" => Ok(Self::Days90),
            "keep" => Ok(Self::Keep),
            _ => Err(CoreError::Malformed(format!("unknown retention window: {s}"))),
        }
    }

    pub const fn max_age_secs(self) -> Option<u64> {
        match self {
            Self::Volatile => Some(0),
            Self::Days7 => Some(7 * SECS_PER_DAY),
            Self::Days30 => Some(30 * SECS_PER_DAY),
            Self::Days90 => Some(90 * SECS_PER_DAY),
            Self::Keep => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Volatile => "volatile",
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::Days90 => "90d",
            Self::Keep => "keep",
        }
    }
}

/// Per-board event store supporting memory-only volatile mode and private NDJSON segments.
pub struct Store {
    dir: PathBuf,
    retention: Retention,
    memory: BTreeMap<String, Vec<Value>>,
}

impl Store {
    /// Opens a store at `dir`. In [`Retention::Volatile`] mode, no directory or file is created.
    pub fn open(dir: &Path, retention: Retention) -> Result<Self, CoreError> {
        if retention != Retention::Volatile {
            ensure_private_dir(dir)?;
            let boards = dir.join(BOARDS_DIR);
            ensure_private_dir(&boards)?;
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            retention,
            memory: BTreeMap::new(),
        })
    }

    pub fn retention(&self) -> Retention {
        self.retention
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Appends a sanitized event record partitioned strictly by `board_id`.
    pub fn append_event(&mut self, board_id: &str, event: &Value) -> Result<(), CoreError> {
        let clean_id = sanitize_board_id(board_id)?;
        if self.retention == Retention::Volatile {
            self.memory
                .entry(clean_id.to_owned())
                .or_default()
                .push(event.clone());
            return Ok(());
        }

        let boards = self.dir.join(BOARDS_DIR);
        ensure_private_dir(&boards)?;
        let path = boards.join(format!("{clean_id}.{JSONL_EXT}"));
        if let Some(meta) = check_not_symlink_or_reparse(&path)? {
            if !meta.is_file() {
                return Err(CoreError::Resource(
                    "board segment path is not a regular file".to_owned(),
                ));
            }
        }

        let row = json!({
            "ts": now_unix_secs(),
            "event": event,
        });
        let mut line = serde_json::to_vec(&row)
            .map_err(|e| CoreError::Malformed(format!("event serialization failed: {e}")))?;
        if line.len() >= MAX_STORED_LINE_BYTES {
            return Err(CoreError::Resource(
                "stored event exceeds line size cap".to_owned(),
            ));
        }
        line.push(b'\n');

        let mut file = open_append_private(&path)?;
        file.write_all(&line)
            .map_err(|e| CoreError::Resource(format!("store write failed: {e}")))?;
        file.flush()
            .map_err(|e| CoreError::Resource(format!("store flush failed: {e}")))?;
        Ok(())
    }

    /// Reads all stored events for a single board.
    pub fn read_board_events(&self, board_id: &str) -> Result<Vec<Value>, CoreError> {
        let clean_id = sanitize_board_id(board_id)?;
        if self.retention == Retention::Volatile {
            return Ok(self.memory.get(clean_id).cloned().unwrap_or_default());
        }

        let path = self
            .dir
            .join(BOARDS_DIR)
            .join(format!("{clean_id}.{JSONL_EXT}"));
        let Some(meta) = check_not_symlink_or_reparse(&path)? else {
            return Ok(Vec::new());
        };
        if !meta.is_file() {
            return Err(CoreError::Resource(
                "board segment path is not a regular file".to_owned(),
            ));
        }

        let file = File::open(&path)
            .map_err(|e| CoreError::Resource(format!("store open failed: {e}")))?;
        let mut reader = BufReader::new(file);
        let mut events = Vec::new();
        while let Some(line) = read_bounded_line(&mut reader, MAX_STORED_LINE_BYTES)? {
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let row: Value = serde_json::from_slice(&line)
                .map_err(|e| CoreError::Malformed(format!("corrupt store line: {e}")))?;
            let event = row
                .get("event")
                .cloned()
                .ok_or_else(|| CoreError::Malformed("stored row missing event field".to_owned()))?;
            events.push(event);
        }
        Ok(events)
    }

    /// Drops persisted events older than the store's retention window relative to `now_secs`.
    pub fn prune_expired(&mut self, now_secs: u64) -> Result<u64, CoreError> {
        if self.retention == Retention::Volatile {
            return Ok(0);
        }
        let Some(max_age) = self.retention.max_age_secs() else {
            return Ok(0);
        };
        let cutoff = now_secs.saturating_sub(max_age);
        let boards = self.dir.join(BOARDS_DIR);
        let Some(meta) = check_not_symlink_or_reparse(&boards)? else {
            return Ok(0);
        };
        if !meta.is_dir() {
            return Err(CoreError::Resource(
                "boards path is not a directory".to_owned(),
            ));
        }

        let entries = fs::read_dir(&boards)
            .map_err(|e| CoreError::Resource(format!("read_dir failed: {e}")))?;
        let mut dropped_total: u64 = 0;

        for entry in entries {
            let entry = entry.map_err(|e| CoreError::Resource(format!("dir entry failed: {e}")))?;
            let path = entry.path();
            let Some(file_meta) = check_not_symlink_or_reparse(&path)? else {
                continue;
            };
            if !file_meta.is_file() {
                continue;
            }
            let is_jsonl = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext == JSONL_EXT);
            let is_hidden = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            if !is_jsonl || is_hidden {
                continue;
            }

            let dropped = prune_segment_file(&boards, &path, cutoff)?;
            dropped_total = dropped_total.saturating_add(dropped);
        }

        Ok(dropped_total)
    }

    /// Clears in-memory state and removes all segment files under `boards/`.
    pub fn purge(&mut self) -> Result<(), CoreError> {
        self.memory.clear();
        if self.retention == Retention::Volatile {
            return Ok(());
        }

        let boards = self.dir.join(BOARDS_DIR);
        let Some(meta) = check_not_symlink_or_reparse(&boards)? else {
            return Ok(());
        };
        if !meta.is_dir() {
            return Err(CoreError::Resource(
                "boards path is not a directory".to_owned(),
            ));
        }

        let entries = fs::read_dir(&boards)
            .map_err(|e| CoreError::Resource(format!("read_dir failed: {e}")))?;
        for entry in entries {
            let entry = entry.map_err(|e| CoreError::Resource(format!("dir entry failed: {e}")))?;
            let path = entry.path();
            let Some(entry_meta) = check_not_symlink_or_reparse(&path)? else {
                continue;
            };
            if !entry_meta.is_file() {
                return Err(CoreError::Resource(
                    "refusing to purge non-regular entry in boards directory".to_owned(),
                ));
            }
            fs::remove_file(&path)
                .map_err(|e| CoreError::Resource(format!("purge remove failed: {e}")))?;
        }
        Ok(())
    }
}

fn prune_segment_file(boards: &Path, path: &Path, cutoff: u64) -> Result<u64, CoreError> {
    let file =
        File::open(path).map_err(|e| CoreError::Resource(format!("store open failed: {e}")))?;
    let mut reader = BufReader::new(file);
    let mut kept: Vec<u8> = Vec::new();
    let mut dropped: u64 = 0;

    while let Some(line) = read_bounded_line(&mut reader, MAX_STORED_LINE_BYTES)? {
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let row: Value = serde_json::from_slice(&line)
            .map_err(|e| CoreError::Malformed(format!("corrupt store line: {e}")))?;
        let ts = row
            .get("ts")
            .and_then(Value::as_u64)
            .ok_or_else(|| CoreError::Malformed("stored row missing numeric ts".to_owned()))?;
        if ts < cutoff {
            dropped = dropped.saturating_add(1);
        } else {
            kept.extend_from_slice(&line);
            if !line.ends_with(b"\n") {
                kept.push(b'\n');
            }
        }
    }
    drop(reader);

    if dropped == 0 {
        return Ok(0);
    }

    if kept.is_empty() {
        fs::remove_file(path)
            .map_err(|e| CoreError::Resource(format!("segment remove failed: {e}")))?;
        return Ok(dropped);
    }

    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| CoreError::Resource("invalid segment filename".to_owned()))?;
    let tmp_path = boards.join(format!(".{stem}.tmp-{}", std::process::id()));
    let _ = check_not_symlink_or_reparse(&tmp_path)?;

    let write_res = (|| -> Result<(), CoreError> {
        let mut tmp = open_write_private(&tmp_path)?;
        tmp.write_all(&kept)
            .map_err(|e| CoreError::Resource(format!("temp write failed: {e}")))?;
        tmp.flush()
            .map_err(|e| CoreError::Resource(format!("temp flush failed: {e}")))?;
        tmp.sync_all()
            .map_err(|e| CoreError::Resource(format!("temp sync failed: {e}")))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Resource(format!("atomic rename failed: {e}")));
    }

    Ok(dropped)
}

fn sanitize_board_id(board_id: &str) -> Result<&str, CoreError> {
    if board_id.is_empty() || board_id.len() > MAX_BOARD_ID_LEN {
        return Err(CoreError::Malformed(
            "board_id must be 1..=128 ASCII characters".to_owned(),
        ));
    }
    if board_id == "." || board_id.contains("..") {
        return Err(CoreError::Malformed(
            "board_id must not contain path traversal".to_owned(),
        ));
    }
    if !board_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(CoreError::Malformed(
            "board_id contains disallowed characters".to_owned(),
        ));
    }
    if is_windows_reserved(board_id) {
        return Err(CoreError::Malformed(
            "board_id uses a reserved device name".to_owned(),
        ));
    }
    Ok(board_id)
}

fn is_windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    matches!(
        stem.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn check_not_symlink_or_reparse(path: &Path) -> Result<Option<fs::Metadata>, CoreError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(CoreError::Resource(
                    "refusing to follow symlink in store path".to_owned(),
                ));
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    return Err(CoreError::Resource(
                        "refusing to follow reparse point in store path".to_owned(),
                    ));
                }
            }
            Ok(Some(meta))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(CoreError::Resource(format!(
            "failed to inspect store path: {e}"
        ))),
    }
}

fn ensure_private_dir(path: &Path) -> Result<(), CoreError> {
    if let Some(meta) = check_not_symlink_or_reparse(path)? {
        if !meta.is_dir() {
            return Err(CoreError::Resource(
                "store path exists and is not a directory".to_owned(),
            ));
        }
        return Ok(());
    }
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(path)
        .map_err(|e| CoreError::Resource(format!("failed to create store directory: {e}")))
}

fn open_append_private(path: &Path) -> Result<File, CoreError> {
    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
        .map_err(|e| CoreError::Resource(format!("failed to open store segment: {e}")))
}

fn open_write_private(path: &Path) -> Result<File, CoreError> {
    let mut opts = OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
        .map_err(|e| CoreError::Resource(format!("failed to open temp segment: {e}")))
}

fn read_bounded_line(reader: &mut impl BufRead, max_bytes: usize) -> Result<Option<Vec<u8>>, CoreError> {
    let mut buf = Vec::new();
    loop {
        let available = reader
            .fill_buf()
            .map_err(|e| CoreError::Resource(format!("store read failed: {e}")))?;
        if available.is_empty() {
            return if buf.is_empty() {
                Ok(None)
            } else {
                Ok(Some(buf))
            };
        }
        let nl_pos = available.iter().position(|&b| b == b'\n');
        let take = nl_pos.map_or(available.len(), |idx| idx.saturating_add(1));
        if buf.len().saturating_add(take) > max_bytes {
            return Err(CoreError::Resource(
                "stored line exceeds maximum byte cap".to_owned(),
            ));
        }
        let Some(slice) = available.get(..take) else {
            return Err(CoreError::Resource("buffer slice out of bounds".to_owned()));
        };
        buf.extend_from_slice(slice);
        reader.consume(take);
        if nl_pos.is_some() {
            return Ok(Some(buf));
        }
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_temp_dir(label: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "ento-zon-store-test-{}-{label}-{}",
            std::process::id(),
            now_unix_secs()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        Ok(dir)
    }

    #[test]
    fn volatile_mode_creates_no_files_and_isolates_boards() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = fresh_temp_dir("volatile")?;
        let mut store = Store::open(&dir, Retention::Volatile)?;
        store.append_event("board-a", &json!({ "id": "e1" }))?;
        store.append_event("board-b", &json!({ "id": "e2" }))?;

        assert!(!dir.exists());
        assert_eq!(store.read_board_events("board-a")?, vec![json!({ "id": "e1" })]);
        assert_eq!(store.read_board_events("board-b")?, vec![json!({ "id": "e2" })]);

        store.purge()?;
        assert!(store.read_board_events("board-a")?.is_empty());
        Ok(())
    }

    #[test]
    fn disk_store_isolates_prunes_and_purges() -> Result<(), Box<dyn std::error::Error>> {
        let dir = fresh_temp_dir("disk")?;
        let res = (|| -> Result<(), Box<dyn std::error::Error>> {
            let mut store = Store::open(&dir, Retention::Days7)?;
            store.append_event("alpha", &json!({ "id": "live-1" }))?;
            store.append_event("beta", &json!({ "id": "live-2" }))?;

            // Overwrite alpha with one stale row and one fresh row for deterministic pruning.
            let alpha_path = dir.join(BOARDS_DIR).join("alpha.jsonl");
            let old_ts: u64 = 100;
            let new_ts: u64 = 10 * SECS_PER_DAY;
            let content = format!(
                "{{\"ts\":{old_ts},\"event\":{{\"id\":\"stale\"}}}}\n\
                 {{\"ts\":{new_ts},\"event\":{{\"id\":\"fresh\"}}}}\n"
            );
            fs::write(&alpha_path, content)?;

            let dropped = store.prune_expired(new_ts.saturating_add(SECS_PER_DAY))?;
            assert_eq!(dropped, 1);
            assert_eq!(
                store.read_board_events("alpha")?,
                vec![json!({ "id": "fresh" })]
            );
            assert_eq!(
                store.read_board_events("beta")?,
                vec![json!({ "id": "live-2" })]
            );

            store.purge()?;
            assert!(store.read_board_events("alpha")?.is_empty());
            assert!(store.read_board_events("beta")?.is_empty());
            Ok(())
        })();
        let _ = fs::remove_dir_all(&dir);
        res
    }

    #[test]
    fn rejects_invalid_board_ids_and_retention() -> Result<(), Box<dyn std::error::Error>> {
        let dir = fresh_temp_dir("invalid")?;
        let mut store = Store::open(&dir, Retention::Volatile)?;
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", "bad id", "CON", "nul.txt"] {
            assert!(store.append_event(bad, &json!({ "ok": false })).is_err());
        }
        assert!(Retention::parse("forever").is_err());
        assert_eq!(Retention::parse("30d")?, Retention::Days30);
        assert_eq!(Retention::Keep.max_age_secs(), None);
        Ok(())
    }
}

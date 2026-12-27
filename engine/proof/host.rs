//! What `os/lib.rt` does, with Rattle's own standard library. It has no unsafe code, so all of it can be proved.
//!
//! Stage 0 can't build that library, so only `ci/prove.sh` uses this.

use std::env;
use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::{self, Errno};
use std::os::fd::IntoRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;

pub const INPUT: u32 = 0;
pub const OUTPUT: u32 = 1;
pub const MESSAGES: u32 = 2;

const INTERRUPTED: u16 = 4;

/// `O_NONBLOCK | O_NOFOLLOW`
const CAREFULLY: i32 = 0o404000;

/// Opens a regular file to read, from a path that ends with its only 0. It refuses a path that is itself a link,
/// a device, a pipe and a folder.
pub fn open(path: &[u8]) -> Option<u32> {
    if path.len() == 0 || path[path.len() - 1] != 0 {
        return None;
    }
    let path = OsStr::from_bytes(&path[..path.len() - 1]);
    let file = OpenOptions::new().read(true).custom_flags(CAREFULLY).open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    Some(file.into_raw_fd() as u32)
}

/// Reads a file into the buffer from an index on. `Some(0)` is the end, or a buffer with no room.
pub fn read(file: u32, buffer: &mut [u8], from: usize) -> Option<usize> {
    if from >= buffer.len() {
        return Some(0);
    }
    loop {
        match io::read(file, &mut buffer[from..]) {
            Ok(count) => return Some(count),
            Err(Errno(INTERRUPTED)) => {}
            Err(_) => return None,
        }
    }
}

/// Writes all of the bytes, and says whether that worked. One call may take only some of them.
pub fn write_all(file: u32, bytes: &[u8]) -> bool {
    let mut rest = bytes;
    while rest.len() > 0 {
        match io::write(file, rest) {
            Ok(0) => return false,
            Ok(count) => rest = &rest[count..],
            Err(Errno(INTERRUPTED)) => {}
            Err(_) => return false,
        }
    }
    true
}

/// A table with this value in each place. If there is no room for it, the program aborts here.
pub fn table<T: Copy + 'static>(value: T, count: usize) -> Option<&'static mut [T]> {
    let mut items = Vec::new();
    for _ in 0..count {
        items.push(value);
    }
    Some(items.leak())
}

/// The program's arguments, each with a 0 after it. The first is its own path.
pub fn arguments() -> &'static [u8] {
    let mut all = Vec::new();
    let mut rest = env::args();
    while let Some(argument) = rest.next_bytes() {
        all.extend_from_slice(argument);
        all.push(0);
    }
    all.leak()
}

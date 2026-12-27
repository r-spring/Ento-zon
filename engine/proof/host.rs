//! What `os/lib.rt` does, with Rattle's own standard library. It has no unsafe code, so all of it can be proved.
//!
//! Stage 0 can't build that library, so only `ci/prove.sh` uses this.

use std::env;
use std::io::{self, Errno};

const INPUT: u32 = 0;
pub const OUTPUT: u32 = 1;
pub const MESSAGES: u32 = 2;

const INTERRUPTED: u16 = 4;

/// Reads standard input into the buffer from an index on. `Some(0)` is the end, or a buffer with no room.
pub fn read(buffer: &mut [u8], from: usize) -> Option<usize> {
    if from >= buffer.len() {
        return Some(0);
    }
    loop {
        match io::read(INPUT, &mut buffer[from..]) {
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

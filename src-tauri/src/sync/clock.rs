//! Change stamps for syncing between Macs.
//!
//! Every synced row carries a `stamp`: the time it was last changed, as a
//! hybrid logical clock, so a later change always gets a bigger stamp even if
//! the Macs' clocks differ a little. Stamps are fixed-width hex, so comparing
//! them as text compares them in time order:
//! `{milliseconds:012x}{counter:04x}{tie:8}`; `tie` is random per launch and
//! only breaks exact ties.
//!
//! SQLite triggers (migration 3) call `sync_stamp()` on every local change
//! and record deletions. While changes from another Mac are being applied,
//! `sync_applying()` is true and the triggers stand aside.

use rusqlite::functions::FunctionFlags;
use rusqlite::Connection;
use std::cell::Cell;
use std::sync::{Mutex, OnceLock};

/// The latest (milliseconds, counter) this Mac has issued or seen.
static CLOCK: Mutex<(u64, u32)> = Mutex::new((0, 0));

fn tie() -> &'static str {
    static TIE: OnceLock<String> = OnceLock::new();
    TIE.get_or_init(|| hex(&random_bytes::<4>()))
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// A new stamp, bigger than every stamp issued or seen before.
pub fn stamp() -> String {
    let mut clock = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
    let now = now_millis();
    if now > clock.0 {
        *clock = (now, 0);
    } else if clock.1 >= 0xffff {
        *clock = (clock.0 + 1, 0);
    } else {
        clock.1 += 1;
    }
    format!("{:012x}{:04x}{}", clock.0, clock.1, tie())
}

/// Move the clock past a stamp from another Mac, so changes made here
/// afterwards win over it even if this Mac's clock is behind.
pub fn observe(stamp: &str) {
    let (Some(millis), Some(counter)) = (
        stamp.get(..12).and_then(|s| u64::from_str_radix(s, 16).ok()),
        stamp.get(12..16).and_then(|s| u32::from_str_radix(s, 16).ok()),
    ) else {
        return;
    };
    let mut clock = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
    if (millis, counter) > *clock {
        *clock = (millis, counter);
    }
}

thread_local! {
    static APPLYING: Cell<bool> = const { Cell::new(false) };
}

/// Run `task` with the change triggers off, to apply another Mac's changes
/// as they are (with their own stamps).
pub fn applying<T>(task: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            APPLYING.with(|a| a.set(self.0));
        }
    }
    let _reset = Reset(APPLYING.with(|a| a.replace(true)));
    task()
}

/// Add `sync_stamp()` and `sync_applying()` to a connection; the change
/// triggers need them.
pub fn register(connection: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS;
    connection.create_scalar_function("sync_stamp", 0, flags, |_| Ok(stamp()))?;
    connection.create_scalar_function("sync_applying", 0, flags, |_| Ok(APPLYING.with(Cell::get)))?;
    Ok(())
}

/// Random bytes from the operating system.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    use rand_core::{OsRng, RngCore};
    let mut bytes = [0u8; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_always_grow_and_pass_stamps_seen() {
        let first = stamp();
        let second = stamp();
        assert!(second > first);

        // A stamp from a Mac whose clock is an hour ahead.
        let ahead = format!("{:012x}{:04x}{}", now_millis() + 3_600_000, 7, "ffffffff");
        observe(&ahead);
        assert!(stamp() > ahead);
    }

    #[test]
    fn hex_round_trips() {
        assert_eq!(unhex(&hex(&[0, 15, 255])).unwrap(), [0, 15, 255]);
        assert!(unhex("abc").is_none());
    }
}

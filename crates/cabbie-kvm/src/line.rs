//! What a log line means for screen focus, and its timestamp.
//!
//! Every product prefixes its lines with `[YYYY-MM-DDTHH:MM:SS]` in local
//! time; Deskflow 1.25 and later add milliseconds
//! (`[YYYY-MM-DDTHH:MM:SS.mmm]`, Qt's `ISODateWithMs`). An explicit `Z` or
//! `±HH:MM` offset is accepted too. Lines printed without a prefix, such as
//! Barrier's `started server` line or a debug build's `\tfile:line`
//! continuation, have no timestamp. See `LOGS.md` for the sources.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};

/// A screen-focus change a log line announces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    /// The pointer left this machine: screen focus off.
    Leave,
    /// The pointer came back: screen focus on.
    Enter,
}

const LEAVING: [&str; 2] = ["leaving screen", "leaving computer"];
const ENTERING: [&str; 2] = ["entering screen", "entering computer"];

/// Reads a line's transition, matching case-insensitively. Deskflow 1.27
/// renamed `leaving screen` / `entering screen` to `leaving computer` /
/// `entering computer`; both forms count. If a line holds both a leaving
/// and an entering phrase, the later one wins.
pub fn transition(line: &str) -> Option<Transition> {
    let lower = line.to_ascii_lowercase();
    let last = |phrases: [&str; 2]| phrases.iter().filter_map(|p| lower.rfind(p)).max();
    match (last(LEAVING), last(ENTERING)) {
        (None, None) => None,
        (Some(_), None) => Some(Transition::Leave),
        (None, Some(_)) => Some(Transition::Enter),
        (Some(l), Some(e)) if l > e => Some(Transition::Leave),
        _ => Some(Transition::Enter),
    }
}

/// Whether a line announces that this machine started as the server.
pub fn started_server(line: &str) -> bool {
    line.to_ascii_lowercase().contains("started server")
}

/// A line's timestamp, as written: a wall-clock time and, rarely, an
/// explicit UTC offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogTime {
    civil: DateTime,
    offset: Option<Offset>,
}

impl LogTime {
    /// The instant this time names, reading a local time in `tz`.
    pub fn to_timestamp(self, tz: &TimeZone) -> Option<Timestamp> {
        match self.offset {
            Some(offset) => offset.to_timestamp(self.civil).ok(),
            None => tz.to_timestamp(self.civil).ok(),
        }
    }
}

/// Parses the `[...]` timestamp prefix of a line, if it has a valid one.
pub fn timestamp(line: &str) -> Option<LogTime> {
    let rest = line.strip_prefix('[')?;
    let (inner, _) = rest.split_once(']')?;
    let b = inner.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    if b[13] != b':' || b[16] != b':' {
        return None;
    }
    let year = digits(&b[0..4])?;
    let month = digits(&b[5..7])?;
    let day = digits(&b[8..10])?;
    let hour = digits(&b[11..13])?;
    let minute = digits(&b[14..16])?;
    let second = digits(&b[17..19])?;
    let mut tail = &b[19..];
    let mut nanos = 0;
    if let Some(frac) = tail.strip_prefix(b".") {
        let n = frac.iter().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 || n > 9 {
            return None;
        }
        nanos = digits(&frac[..n])? * 10i32.pow(9 - n as u32);
        tail = &frac[n..];
    }
    let offset = parse_offset(tail)?;
    let civil = DateTime::new(
        year as i16,
        month as i8,
        day as i8,
        hour as i8,
        minute as i8,
        second as i8,
        nanos,
    )
    .ok()?;
    Some(LogTime { civil, offset })
}

/// Parses nothing, `Z`, `±HH:MM` or `±HHMM`. The outer `None` is an error.
fn parse_offset(b: &[u8]) -> Option<Option<Offset>> {
    let sign = match b.first() {
        None => return Some(None),
        Some(b'Z') if b.len() == 1 => return Some(Some(Offset::UTC)),
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return None,
    };
    let (h, m) = match &b[1..] {
        [h1, h2, b':', m1, m2] | [h1, h2, m1, m2] => (digits(&[*h1, *h2])?, digits(&[*m1, *m2])?),
        _ => return None,
    };
    if h > 23 || m > 59 {
        return None;
    }
    Offset::from_seconds(sign * (h * 3600 + m * 60))
        .ok()
        .map(Some)
}

fn digits(b: &[u8]) -> Option<i32> {
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(b).ok()?.parse().ok()
}

#[cfg(test)]
#[path = "line_tests.rs"]
mod tests;

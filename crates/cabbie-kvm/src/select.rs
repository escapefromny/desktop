//! Chooses which candidate log to follow.

use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::error::Rejection;
use crate::follow::{TAIL_BYTES, read_tail};
use crate::line;
use crate::product::Product;

/// A log that might belong to a running server process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    pub product: Product,
    pub pid: u32,
    /// The process's arguments don't state its role, so the log must show
    /// a `started server` line.
    pub needs_server_line: bool,
}

/// The candidate whose newest timestamped entry is the most recent, among
/// those whose newest entry is at most [`crate::LOG_STALE_AFTER`] old
/// (entries in the future count as fresh). Ties go to the earlier
/// candidate. Otherwise every candidate with the reason it was passed over.
pub fn choose(
    candidates: &[Candidate],
    now: Timestamp,
    tz: &TimeZone,
) -> Result<Candidate, Vec<(PathBuf, Rejection)>> {
    let mut best: Option<(&Candidate, Timestamp)> = None;
    let mut rejected = Vec::new();
    for candidate in candidates {
        match newest_entry(candidate, tz) {
            Err(why) => rejected.push((candidate.path.clone(), why)),
            Ok(newest) => {
                let age = Duration::try_from(now.duration_since(newest)).unwrap_or(Duration::ZERO);
                if crate::is_stale(age) {
                    rejected.push((candidate.path.clone(), Rejection::Stale { age }));
                } else if best.is_none_or(|(_, t)| newest > t) {
                    best = Some((candidate, newest));
                }
            }
        }
    }
    best.map(|(c, _)| c.clone()).ok_or(rejected)
}

fn newest_entry(candidate: &Candidate, tz: &TimeZone) -> Result<Timestamp, Rejection> {
    let unreadable = |e: io::Error| match e.kind() {
        io::ErrorKind::NotFound => Rejection::Missing,
        _ => Rejection::Unreadable(e.to_string()),
    };
    let mut file = File::open(&candidate.path).map_err(unreadable)?;
    let len = file.metadata().map_err(unreadable)?.len();
    let (lines, _) = read_tail(&mut file, len, TAIL_BYTES).map_err(unreadable)?;
    if candidate.needs_server_line && !lines.iter().any(|l| line::started_server(l)) {
        return Err(Rejection::NotServer);
    }
    lines
        .iter()
        .rev()
        .find_map(|l| line::timestamp(l)?.to_timestamp(tz))
        .ok_or(Rejection::NoTimestamp)
}

#[cfg(test)]
#[path = "select_tests.rs"]
mod tests;

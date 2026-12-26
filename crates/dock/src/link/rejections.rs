//! What the reader does with a line it rejects (`PROTOCOL.md`, "Lines"):
//! drops it, logs the first of each class with at most [`log::SHOWN`]
//! bytes of it, counts the rest, and carries on.
use crate::log::{self, Tally};
use crate::protocol::{DecodeError, Reject};

#[derive(Debug, Default)]
pub struct Rejections {
    tallies: [Tally; Reject::ALL.len()],
    /// Messages that came at a time they mean nothing, by type.
    untimely: Vec<(&'static str, Tally)>,
}

impl Rejections {
    /// Notes a rejected line; returns the log line, when one is due.
    pub fn reject(&mut self, e: &DecodeError, line: &[u8]) -> Option<String> {
        let i = Reject::ALL.iter().position(|&r| r == e.reject)?;
        let tally = &mut self.tallies[i];
        if !tally.note() {
            return None;
        }
        let shown = log::shown_bytes(line);
        let n = tally.count();
        let count = if n > 1 {
            format!(" ({n} so far)")
        } else {
            String::new()
        };
        Some(format!(
            "rejected a line from the host{count}: {e}: {shown}"
        ))
    }

    /// Notes a valid message that came when it means nothing.
    pub fn untimely(&mut self, kind: &'static str) -> Option<String> {
        let i = match self.untimely.iter().position(|(k, _)| *k == kind) {
            Some(i) => i,
            None => {
                self.untimely.push((kind, Tally::default()));
                self.untimely.len() - 1
            }
        };
        let tally = &mut self.untimely[i].1;
        tally.note().then(|| {
            let n = tally.count();
            format!("ignored a {kind} from the host that came at the wrong time ({n} so far)")
        })
    }

    /// How many lines of `reject` were dropped.
    pub fn count(&self, reject: Reject) -> u64 {
        let i = Reject::ALL.iter().position(|&r| r == reject);
        i.map_or(0, |i| self.tallies[i].count())
    }

    /// Logs what [`Rejections::reject`] says.
    pub fn log(message: Option<String>) {
        if let Some(m) = message {
            log::line(m);
        }
    }
}

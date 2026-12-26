//! Why the watcher could not follow a log. Every failure leaves screen
//! focus on; the binary logs each [`WatchError`] it receives, once.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// Why a candidate log was passed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// The file does not exist.
    Missing,
    /// The file exists but could not be read.
    Unreadable(String),
    /// No line in the file's tail carries a timestamp this crate can parse.
    NoTimestamp,
    /// The newest entry is older than [`crate::LOG_STALE_AFTER`].
    Stale { age: Duration },
    /// The process's role is unknown and the log has no `started server`
    /// line, so this machine is not known to be the server.
    NotServer,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::Missing => f.write_str("missing"),
            Rejection::Unreadable(e) => write!(f, "unreadable ({e})"),
            Rejection::NoTimestamp => f.write_str("no timestamped entry"),
            Rejection::Stale { age } => {
                write!(f, "newest entry {} minutes old", age.as_secs() / 60)
            }
            Rejection::NotServer => f.write_str("no `started server` line"),
        }
    }
}

/// A watcher failure. Screen focus is on whenever one is reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchError {
    /// The proc filesystem could not be listed.
    ProcScan { root: PathBuf, error: String },
    /// A server process is running but none of its logs can be followed.
    NoUsableLog { rejected: Vec<(PathBuf, Rejection)> },
    /// The chosen log failed while being opened or read.
    Follow { path: PathBuf, error: String },
    /// inotify could not watch the log's directory, or reported an error.
    Inotify { path: PathBuf, error: String },
    /// The watcher thread panicked.
    Panicked,
}

impl fmt::Display for WatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KVM watcher failed, screen focus assumed on: ")?;
        match self {
            WatchError::ProcScan { root, error } => {
                write!(f, "cannot scan {}: {error}", root.display())
            }
            WatchError::NoUsableLog { rejected } => {
                f.write_str("no usable log")?;
                for (i, (path, why)) in rejected.iter().enumerate() {
                    let sep = if i == 0 { " (" } else { "; " };
                    write!(f, "{sep}{}: {why}", path.display())?;
                }
                if !rejected.is_empty() {
                    f.write_str(")")?;
                }
                Ok(())
            }
            WatchError::Follow { path, error } => {
                write!(f, "cannot read {}: {error}", path.display())
            }
            WatchError::Inotify { path, error } => {
                write!(f, "cannot watch {}: {error}", path.display())
            }
            WatchError::Panicked => f.write_str("the watcher thread panicked"),
        }
    }
}

impl std::error::Error for WatchError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_usable_log_lists_every_rejection() {
        let e = WatchError::NoUsableLog {
            rejected: vec![
                ("/a.log".into(), Rejection::Missing),
                (
                    "/b.log".into(),
                    Rejection::Unreadable("Permission denied".into()),
                ),
                ("/c.log".into(), Rejection::NoTimestamp),
                (
                    "/d.log".into(),
                    Rejection::Stale {
                        age: Duration::from_secs(9 * 3600),
                    },
                ),
                ("/e.log".into(), Rejection::NotServer),
            ],
        };
        assert_eq!(
            e.to_string(),
            "KVM watcher failed, screen focus assumed on: no usable log (/a.log: missing; \
             /b.log: unreadable (Permission denied); /c.log: no timestamped entry; \
             /d.log: newest entry 540 minutes old; /e.log: no `started server` line)"
        );
    }

    #[test]
    fn every_variant_names_screen_focus_on() {
        let all = [
            WatchError::ProcScan {
                root: "/proc".into(),
                error: "denied".into(),
            },
            WatchError::NoUsableLog { rejected: vec![] },
            WatchError::Follow {
                path: "/x".into(),
                error: "gone".into(),
            },
            WatchError::Inotify {
                path: "/".into(),
                error: "limit".into(),
            },
            WatchError::Panicked,
        ];
        let text: Vec<String> = all.iter().map(ToString::to_string).collect();
        for t in &text {
            assert!(
                t.starts_with("KVM watcher failed, screen focus assumed on: "),
                "{t}"
            );
        }
        assert!(text[0].ends_with("cannot scan /proc: denied"));
        assert!(text[1].ends_with("no usable log"));
        assert!(text[2].ends_with("cannot read /x: gone"));
        assert!(text[3].ends_with("cannot watch /: limit"));
        assert!(text[4].ends_with("the watcher thread panicked"));
    }
}

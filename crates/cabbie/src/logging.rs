//! Logging for `cabbie serve`: the `log` facade, written to stderr, which
//! the systemd user unit sends to the journal.
//!
//! The level comes from `RUST_LOG`, read the usual way but kept small: a
//! comma-separated list of `level` or `target=level` directives. Only the
//! targets `cabbie` (covering every `cabbie*` crate) and the bare default
//! matter; other crates log at `warn` unless the default says otherwise.
//! Without `RUST_LOG`, cabbie logs at `info`. Key events are logged only at
//! `trace` (keys.md, Errors and edge cases), and turning that on prints a
//! warning at startup.

use std::io::Write;

use log::{LevelFilter, Log, Metadata, Record};

/// The levels a `RUST_LOG` value sets: cabbie's, and everything else's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Levels {
    pub cabbie: LevelFilter,
    pub other: LevelFilter,
}

fn level(text: &str) -> Option<LevelFilter> {
    text.trim().parse().ok()
}

/// Parses `RUST_LOG`. Unknown or malformed directives are ignored.
pub fn parse(rust_log: Option<&str>) -> Levels {
    let mut cabbie = None;
    let mut default = None;
    for directive in rust_log.unwrap_or("").split(',') {
        match directive.split_once('=') {
            Some((target, lvl)) if target.trim() == "cabbie" => cabbie = level(lvl).or(cabbie),
            Some(_) => {}
            None => default = level(directive).or(default),
        }
    }
    Levels {
        cabbie: cabbie.or(default).unwrap_or(LevelFilter::Info),
        other: default.unwrap_or(LevelFilter::Warn),
    }
}

fn is_cabbie(target: &str) -> bool {
    target == "cabbie" || target.starts_with("cabbie_") || target.starts_with("cabbie::")
}

/// Writes records to stderr as `LEVEL target: message`.
#[derive(Debug)]
pub struct StderrLogger(pub Levels);

impl StderrLogger {
    fn allows(&self, target: &str, level: log::Level) -> bool {
        let max = if is_cabbie(target) {
            self.0.cabbie
        } else {
            self.0.other
        };
        level <= max
    }
}

impl Log for StderrLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.allows(metadata.target(), metadata.level())
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            let _ = writeln!(
                std::io::stderr().lock(),
                "{} {}: {}",
                record.level(),
                record.target(),
                record.args()
            );
        }
    }

    fn flush(&self) {}
}

/// The startup warning trace logging needs, if `levels` turn it on.
pub fn trace_warning(levels: Levels) -> Option<&'static str> {
    (levels.cabbie >= LevelFilter::Trace)
        .then_some("trace logging is on: every key press and release is written to the log")
}

/// Installs the logger for `RUST_LOG` and prints the trace warning.
pub fn init() {
    let levels = parse(std::env::var("RUST_LOG").ok().as_deref());
    let max = levels.cabbie.max(levels.other);
    // The logger lives as long as the process; `log` needs it `'static`.
    let logger: &'static StderrLogger = Box::leak(Box::new(StderrLogger(levels)));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(max);
    }
    if let Some(w) = trace_warning(levels) {
        log::warn!("{w}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use LevelFilter::*;

    #[test]
    fn defaults_without_rust_log() {
        assert_eq!(
            parse(None),
            Levels {
                cabbie: Info,
                other: Warn
            }
        );
        assert_eq!(
            parse(Some("")),
            Levels {
                cabbie: Info,
                other: Warn
            }
        );
    }

    #[test]
    fn cabbie_directives_set_cabbie_only() {
        assert_eq!(
            parse(Some("cabbie=trace")),
            Levels {
                cabbie: Trace,
                other: Warn
            }
        );
        assert_eq!(
            parse(Some("cabbie=debug,notify=trace")),
            Levels {
                cabbie: Debug,
                other: Warn
            }
        );
        assert_eq!(
            parse(Some(" cabbie = error ")),
            Levels {
                cabbie: Error,
                other: Warn
            }
        );
    }

    #[test]
    fn a_bare_level_sets_the_default_for_both() {
        assert_eq!(
            parse(Some("debug")),
            Levels {
                cabbie: Debug,
                other: Debug
            }
        );
        assert_eq!(
            parse(Some("warn,cabbie=trace")),
            Levels {
                cabbie: Trace,
                other: Warn
            }
        );
        assert_eq!(
            parse(Some("cabbie=trace,off")),
            Levels {
                cabbie: Trace,
                other: Off
            }
        );
    }

    #[test]
    fn malformed_directives_are_ignored() {
        assert_eq!(
            parse(Some("cabbie=loud,=,,x")),
            Levels {
                cabbie: Info,
                other: Warn
            }
        );
    }

    #[test]
    fn cabbie_targets() {
        for t in [
            "cabbie",
            "cabbie::serve",
            "cabbie_devices::daemon::run",
            "cabbie_core",
        ] {
            assert!(is_cabbie(t), "{t}");
        }
        for t in ["notify", "mio::poll", "cabbies", "xcabbie"] {
            assert!(!is_cabbie(t), "{t}");
        }
    }

    #[test]
    fn key_events_need_trace() {
        let info = StderrLogger(parse(None));
        assert!(!info.allows("cabbie_devices::daemon::run", log::Level::Trace));
        assert!(info.allows("cabbie_devices::daemon::run", log::Level::Info));
        assert!(!info.allows("notify", log::Level::Info));
        assert!(info.allows("notify", log::Level::Warn));
        let trace = StderrLogger(parse(Some("cabbie=trace")));
        assert!(trace.allows("cabbie_devices::daemon::run", log::Level::Trace));
        assert!(!trace.allows("mio", log::Level::Trace));
    }

    #[test]
    fn trace_warns_at_startup() {
        assert!(
            trace_warning(parse(Some("cabbie=trace")))
                .unwrap()
                .contains("every key press")
        );
        assert!(trace_warning(parse(Some("trace"))).is_some());
        assert_eq!(trace_warning(parse(Some("cabbie=debug"))), None);
        assert_eq!(trace_warning(parse(None)), None);
    }
}

//! Opt-in logging: nothing is written unless `EFNY_GTK4_MENUS_LOG` is set,
//! to `stderr` or to a file path (appended). Plain Rust, no GLib, so the
//! gate can log before the module touches anything else.
//!
//! A line: `[gtk4-menus] t=<s since the first line> pid=<pid> <message>`.
#![deny(unsafe_code)]

use std::fmt::Arguments;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

/// The environment variable that turns logging on.
pub(crate) const LOG_ENV: &str = "EFNY_GTK4_MENUS_LOG";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Sink {
    Off,
    Stderr,
    File(PathBuf),
}

/// The sink a value of `EFNY_GTK4_MENUS_LOG` names: unset or empty is off.
pub(crate) fn sink_for(value: Option<std::ffi::OsString>) -> Sink {
    match value {
        None => Sink::Off,
        Some(v) if v.is_empty() => Sink::Off,
        Some(v) if v == "stderr" => Sink::Stderr,
        Some(v) => Sink::File(PathBuf::from(v)),
    }
}

fn sink() -> &'static Sink {
    static SINK: OnceLock<Sink> = OnceLock::new();
    SINK.get_or_init(|| sink_for(std::env::var_os(LOG_ENV)))
}

/// Whether logging is on; callers skip formatting when it is not.
pub(crate) fn enabled() -> bool {
    *sink() != Sink::Off
}

/// Seconds since the module's first log line (monotonic).
fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

pub(crate) fn write(args: Arguments<'_>) {
    let line = format!(
        "[gtk4-menus] t={:.6} pid={} {}\n",
        now(),
        std::process::id(),
        args
    );
    match sink() {
        Sink::Off => {}
        Sink::Stderr => {
            let _ = std::io::stderr().write_all(line.as_bytes());
        }
        Sink::File(path) => {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = f.write_all(line.as_bytes());
            }
        }
    }
}

/// `log!("fmt", args...)`: one log line, formatted only when logging is on.
macro_rules! log {
    ($($arg:tt)*) => {
        if $crate::log::enabled() {
            $crate::log::write(format_args!($($arg)*));
        }
    };
}
pub(crate) use log;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sinks() {
        assert_eq!(sink_for(None), Sink::Off);
        assert_eq!(sink_for(Some("".into())), Sink::Off);
        assert_eq!(sink_for(Some("stderr".into())), Sink::Stderr);
        assert_eq!(
            sink_for(Some("/x/log".into())),
            Sink::File(PathBuf::from("/x/log"))
        );
        assert_eq!(
            sink_for(Some("rel.log".into())),
            Sink::File(PathBuf::from("rel.log"))
        );
    }
}

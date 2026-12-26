//! No key data in the log below trace (keys.md, Errors and edge cases:
//! "Combos and key codes are never logged unless `RUST_LOG=cabbie=trace`
//! is set"): the diagnostics dump, a failed release and a lock pressed
//! while unknown name keys only at trace.

use std::cell::RefCell;
use std::io;

use log::{Level, LevelFilter, Metadata, Record};

use super::*;
use crate::fixtures::*;

thread_local! {
    static LINES: RefCell<Vec<(Level, String)>> = const { RefCell::new(Vec::new()) };
}

/// Records each thread's lines on that thread, so parallel tests do not
/// see each other's. The daemon under test runs on the test's thread.
struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &Record<'_>) {
        let line = (record.level(), record.args().to_string());
        LINES.with(|l| l.borrow_mut().push(line));
    }
    fn flush(&self) {}
}

static CAPTURE: Capture = Capture;

/// Runs `f` and returns what it logged (on this thread).
pub(super) fn logged(f: impl FnOnce()) -> Vec<(Level, String)> {
    let _ = log::set_logger(&CAPTURE);
    log::set_max_level(LevelFilter::Trace);
    LINES.with(|l| l.borrow_mut().clear());
    f();
    LINES.with(|l| l.borrow_mut().drain(..).collect())
}

/// The lines at `max` or above.
fn at_least(lines: &[(Level, String)], max: Level) -> Vec<&str> {
    lines
        .iter()
        .filter(|(level, _)| *level <= max)
        .map(|(_, l)| l.as_str())
        .collect()
}

/// The lines at info or above (what a default log keeps).
fn by_default(lines: &[(Level, String)]) -> Vec<&str> {
    at_least(lines, Level::Info)
}

/// The lines below trace (what `RUST_LOG=cabbie=debug` keeps).
fn below_trace(lines: &[(Level, String)]) -> Vec<&str> {
    at_least(lines, Level::Debug)
}

fn rig_holding_q() -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    rig.daemon.engine.held.push((kb, key("Q")));
    rig.take();
    rig
}

#[test]
fn the_dump_counts_the_keys_down_and_names_them_only_at_trace() {
    let mut rig = rig_holding_q();
    let lines = logged(|| {
        rig.control(Control::DumpDiagnostics);
    });
    let default = by_default(&lines);
    assert!(
        default.contains(&"diagnostics: 1 output key(s) down"),
        "{default:?}"
    );
    let debug = below_trace(&lines);
    assert!(debug.iter().all(|l| !l.contains("[Q]")), "{debug:?}");
    let trace = (Level::Trace, "diagnostics: output keys down [Q]".to_owned());
    assert!(lines.contains(&trace), "{lines:?}");
}

struct BrokenSink;

impl Sink for BrokenSink {
    fn key(&mut self, _code: u16, _value: i32) -> io::Result<()> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn pointer(&mut self, _events: &[RawEvent]) -> io::Result<()> {
        Ok(())
    }
    fn release_all(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_failed_release_does_not_name_the_key_by_default() {
    let mut rig = rig_holding_q();
    rig.daemon.parts.sink = Box::new(BrokenSink);
    // What is left after the engine's own releases (shutdown, disable).
    let lines = logged(|| rig.daemon.release_rest());
    let default = by_default(&lines);
    assert!(
        default
            .iter()
            .any(|l| l.starts_with("releasing a held key: ")),
        "{default:?}"
    );
    let debug = below_trace(&lines);
    assert!(debug.iter().all(|l| !l.contains('Q')), "{debug:?}");
    assert!(
        lines.contains(&(Level::Trace, "the key was Q".to_owned())),
        "{lines:?}"
    );
}

#[test]
fn a_lock_pressed_while_unknown_is_named_only_at_trace() {
    // An Apple keyboard has no Num Lock LED, so Num Lock is unknown.
    let mut rig = rig_holding_q();
    let kb = rig.id("event4");
    let lines = logged(|| {
        rig.msg(k(kb, "NUMLOCK", 1));
    });
    let debug = below_trace(&lines);
    assert!(debug.iter().all(|l| !l.contains("NUMLOCK")), "{debug:?}");
    let trace = (
        Level::Trace,
        "NUMLOCK pressed while its state is unknown".to_owned(),
    );
    assert!(lines.contains(&trace), "{lines:?}");
}

#[test]
fn a_held_keyboard_is_logged_once_and_its_grab_like_any_other() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        ..RigOptions::default()
    });
    rig.outcome("event4", &[Outcome::Held]);
    let lines = logged(|| rig.daemon.start().unwrap());
    let default = by_default(&lines);
    let held = "Apple Inc. Magic Keyboard (event4) has a key or button down; \
                grabbing it once everything on it is released";
    assert_eq!(
        default.iter().filter(|l| **l == held).count(),
        1,
        "{default:?}"
    );
    assert!(default.contains(&"0 keyboard(s) grabbed, 0 pointer(s) watched"));
    assert!(default.contains(&"1 keyboard(s) to grab once their keys are released"));
    assert!(
        !default.iter().any(|l| l.starts_with("no keyboards found")),
        "{default:?}"
    );
    // What it sends while it waits logs nothing, at any level.
    let kb = rig.id("event4");
    let lines = logged(|| {
        rig.msg(k(kb, "A", 0));
        rig.msg(k(kb, "A", 1));
    });
    assert_eq!(lines, []);
    let lines = logged(|| {
        rig.msg(DeviceMsg::Grabbed {
            dev: kb,
            serial: 1,
            leds: None,
        });
    });
    let default = by_default(&lines);
    assert!(
        default
            .iter()
            .any(|l| l.starts_with("grabbed Apple Inc. Magic Keyboard (event4) as ")),
        "{default:?}"
    );
}

#[test]
fn a_deferred_grab_another_program_holds_is_logged_as_busy() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        ..RigOptions::default()
    });
    rig.outcome("event4", &[Outcome::Held]);
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    let lines = logged(|| {
        rig.msg(DeviceMsg::GrabFailed {
            dev: kb,
            serial: 1,
            busy: true,
            error: "Device or resource busy".into(),
        });
    });
    let busy = "Apple Inc. Magic Keyboard (event4) is grabbed by another program; \
                not retrying until it is replugged";
    assert!(lines.contains(&(Level::Warn, busy.to_owned())), "{lines:?}");
}

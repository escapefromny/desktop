//! Effects: what the engine asks for that only the daemon can do.
//!
//! [`DaemonEffect`]s are the daemon's own (keys.md, Lifecycle): the
//! emergency release (Left Ctrl + Left Alt + Escape held 2 s, or F16:
//! [`Effect::EmergencyDisable`]), the diagnostics dump (F15:
//! [`Effect::DiagnosticsDump`]) and `toggle_enabled`. The engine detects
//! them and emits them; pacing splits them off ([`crate::daemon::Step`])
//! and the daemon disables itself or writes the dump. Everything else
//! goes to an [`Effects`] handler: exec, notifications and builtins.

use std::process::{Command, Stdio};

use cabbie_config::Builtin;
use cabbie_core::Effect;

use crate::daemon::Leds;

/// An effect the daemon carries out itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DaemonEffect {
    /// The emergency release: `SetEnabled(false)`, after the engine's
    /// releases are written.
    EmergencyRelease,
    /// F15: the diagnostics dump to the log.
    DiagnosticsDump,
    /// `toggle_enabled`: `SetEnabled` to the opposite of now.
    ToggleEnabled,
}

/// Carries out engine effects. `context` is the context report line, for
/// builtins that show it.
pub trait Effects {
    fn run(&mut self, effect: Effect, context: &mut dyn FnMut() -> String);

    /// cabbie's own Caps Lock or Num Lock press toggled a lock (keys.md,
    /// Features and settings: lock state notifications). `before` is
    /// `None` when no keyboard had reported its LEDs yet. The LED state a
    /// keyboard reports when it is opened is not a change.
    fn locks_changed(&mut self, _before: Option<Leds>, _after: Leds) {}
}

/// The effect handler until desktop notifications are wired in: `exec`
/// spawns the command detached (no shell); notifications and the
/// diagnostics builtin are written to the log; `log_context` logs the
/// context line. Other builtins are logged as not available yet.
#[derive(Clone, Copy, Debug, Default)]
pub struct LogEffects;

impl Effects for LogEffects {
    fn run(&mut self, effect: Effect, context: &mut dyn FnMut() -> String) {
        match effect {
            Effect::Exec(argv) => spawn(&argv),
            Effect::Notify(text) => log::info!("notification: {text}"),
            Effect::Builtin(Builtin::LogContext) | Effect::Builtin(Builtin::Diagnostics) => {
                log::info!("context: {}", context())
            }
            Effect::Builtin(b) => log::info!("builtin {b:?} is not available in this build"),
            // Nothing here watches IBus, so the engine assumes it runs.
            Effect::UnicodeSkipped => {
                log::info!("a unicode action was skipped: IBus is not running")
            }
            // Pacing hands these to the daemon; they never come here.
            Effect::DiagnosticsDump | Effect::EmergencyDisable => {
                log::warn!("{effect:?} reached the effects handler; ignored")
            }
        }
    }
}

/// Spawns `argv` with no shell and null stdio, and reaps it on a thread so
/// it never lingers as a zombie.
pub fn spawn(argv: &[String]) {
    let Some((program, args)) = argv.split_first() else {
        log::warn!("exec with an empty command");
        return;
    };
    let child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match child {
        Ok(mut child) => {
            let name = program.clone();
            let reaper = std::thread::Builder::new()
                .name("cabbie-exec".into())
                .spawn(move || {
                    if let Err(e) = child.wait() {
                        log::warn!("exec {name}: {e}");
                    }
                });
            if let Err(e) = reaper {
                log::warn!("exec {program}: cannot start its reaper: {e}");
            }
        }
        Err(e) => log::warn!("exec {program}: {e}"),
    }
}

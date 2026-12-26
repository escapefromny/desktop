//! The engine's effects as cabbie serve carries them out: exec, desktop
//! notifications, the diagnostics notification, `log_context`, and the
//! notification and numpad toggles.

use std::sync::mpsc::Sender;

use cabbie_config::{Builtin, Setting, SettingValue};
use cabbie_core::Effect;
use cabbie_dbus::notifications::{Notification, Notifier};
use cabbie_dbus::{Log, Status};
use cabbie_devices::daemon::{Control, Effects, EngineRemapper, Event, Leds, spawn};
use cabbie_devices::serve::ServeEvent;

use super::lock;
use super::snapshot::Shared;

/// Carries out effects on the daemon's main thread without blocking it:
/// notifications are queued, and a toggled setting is saved on
/// `cabbie-runtime`.
pub struct DesktopEffects {
    pub shared: Shared,
    pub notifier: Notifier,
    pub tx: Sender<ServeEvent>,
    /// Where a `forced_numpad` the builtin set goes to be saved.
    pub persist: Sender<(Setting, SettingValue)>,
    /// `toggle_capslock_notify` and `toggle_numlock_notify`: runtime only,
    /// over the config's `[notifications]`, for the life of the daemon.
    pub capslock: Option<bool>,
    pub numlock: Option<bool>,
    /// Where the IBus warning is logged.
    pub log: Log,
}

/// The IBus warning's log line (keys.md, Errors and edge cases).
pub const IBUS_MISSING: &str =
    "IBus is not running: unicode actions are skipped and Option acts as Alt until it runs";

impl DesktopEffects {
    fn capslock_on(&self) -> bool {
        self.capslock
            .unwrap_or_else(|| lock(&self.shared).notifications.capslock)
    }

    fn numlock_on(&self) -> bool {
        self.numlock
            .unwrap_or_else(|| lock(&self.shared).notifications.numlock)
    }

    fn diagnostics(&self) {
        let snap = lock(&self.shared);
        let status = Status::new(snap.engine.clone(), None);
        let n = Notification::diagnostics(&status, snap.device.as_ref());
        drop(snap);
        self.notifier.send(n);
    }

    /// Flips `forced_numpad` on the engine, from its own value, so two
    /// quick toggles never read the same stale state; the daemon observes
    /// it, which notifies and announces it.
    fn toggle_forced_numpad(&self) {
        let persist = self.persist.clone();
        let flip = Control::Run(Box::new(move |e: &mut EngineRemapper, _| {
            let on = !e.engine().settings().forced_numpad;
            let value = SettingValue::Bool(on);
            if e.engine_mut()
                .set_setting(Setting::ForcedNumpad, value)
                .is_ok()
            {
                let _ = persist.send((Setting::ForcedNumpad, value));
            }
        }));
        let _ = self.tx.send(Event::Control(flip));
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

impl Effects for DesktopEffects {
    fn run(&mut self, effect: Effect, context: &mut dyn FnMut() -> String) {
        match effect {
            Effect::Exec(argv) => spawn(&argv),
            Effect::Notify(text) => self.notifier.send(Notification::text(text)),
            Effect::Builtin(Builtin::Diagnostics) => self.diagnostics(),
            Effect::Builtin(Builtin::LogContext) => log::info!("context: {}", context()),
            Effect::Builtin(Builtin::ToggleForcedNumpad) => self.toggle_forced_numpad(),
            Effect::Builtin(Builtin::ToggleCapslockNotify) => {
                let on = !self.capslock_on();
                self.capslock = Some(on);
                log::info!("Caps Lock notifications {}", on_off(on));
            }
            Effect::Builtin(Builtin::ToggleNumlockNotify) => {
                let on = !self.numlock_on();
                self.numlock = Some(on);
                log::info!("Num Lock notifications {}", on_off(on));
            }
            // IBus is not running: one log line and one notification per
            // session, with the first action actually skipped.
            Effect::UnicodeSkipped => {
                if self.notifier.ibus_missing() {
                    (self.log)(IBUS_MISSING);
                }
            }
            // The engine types the context itself, and the daemon toggles
            // enabled, the emergency release and the dump: none comes here.
            other => log::warn!("{other:?} reached the effects handler; ignored"),
        }
    }

    fn locks_changed(&mut self, before: Option<Leds>, after: Leds) {
        let before = before.unwrap_or(Leds {
            numlock: false,
            capslock: false,
        });
        if before.capslock != after.capslock && self.capslock_on() {
            self.notifier.send(Notification::capslock(after.capslock));
        }
        if before.numlock != after.numlock && self.numlock_on() {
            self.notifier.send(Notification::numlock(after.numlock));
        }
    }
}

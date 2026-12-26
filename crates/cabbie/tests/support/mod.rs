//! Shared by the defaults tests: the shipped tree, scenarios in the
//! inventory's default test environment, and an engine driver for what
//! `cabbie test` cannot express (held keys across a timeout, focus
//! changes).

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use cabbie_config::{Config, Focus, Key};
use cabbie_core::probe::{self, Keyboard, Report, Scenario};
use cabbie_core::{DeviceId, DeviceInfo, Engine, KeyValue, ManualClock, Output};

#[path = "../../../../tools/configs_dir.rs"]
mod configs_dir;

/// The shipped tree: `keys/` of the configs repo (`$EFNY_CONFIGS_DIR`,
/// else `configs` beside the code repo). Fails, naming the variable, when
/// it is not there.
pub fn defaults_dir() -> PathBuf {
    configs_dir::configs_dir("keys").join("keys")
}

/// The shipped tree, loaded once per test binary.
pub fn config() -> Arc<Config> {
    static CONFIG: OnceLock<Arc<Config>> = OnceLock::new();
    Arc::clone(CONFIG.get_or_init(|| {
        let config = cabbie_config::load(&[defaults_dir()])
            .unwrap_or_else(|e| panic!("the shipped tree does not load:\n{e}"));
        Arc::new(config)
    }))
}

/// A scenario in the inventory's default test environment (README.md,
/// Default test environment): an Apple keyboard, every feature on, and
/// Option characters off, so Option rows in app keymaps are reachable.
pub fn scenario(app: &str) -> Scenario {
    let mut s = Scenario::new(app);
    s.settings
        .push(Scenario::setting("option_chars=off").unwrap());
    s
}

/// [`scenario`] with Enter-to-rename disarmed (`enter_rename = false`).
pub fn disarmed(app: &str) -> Scenario {
    let mut s = scenario(app);
    s.state.push(("enter_rename".into(), "false".into()));
    s
}

/// Adds `name=value` settings, replacing any earlier value.
pub fn set(s: &mut Scenario, text: &str) {
    let (setting, value) = Scenario::setting(text).unwrap();
    s.settings.retain(|(k, _)| *k != setting);
    s.settings.push((setting, value));
}

/// Plays `steps` in `s` and returns the report.
pub fn run(mut s: Scenario, steps: &[&str]) -> Report {
    for step in steps {
        s.steps.push(Scenario::step(step).unwrap());
    }
    probe::run(&config(), &s).unwrap()
}

/// The output tokens of each step, joined as the report prints them.
pub fn outputs(r: &Report) -> Vec<String> {
    r.steps.iter().map(|s| s.output.join(", ")).collect()
}

/// A state variable's value after the last step, as the report prints it.
pub fn state(r: &Report, name: &str) -> String {
    let (_, v) = r
        .state
        .iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no state variable `{name}`"));
    match v {
        cabbie_config::StateValue::Bool(b) => b.to_string(),
        cabbie_config::StateValue::Str(s) => s.to_string(),
    }
}

const DEVICE: DeviceId = DeviceId(1);

/// An engine set up like `cabbie_core::probe::run` sets one up, on a clock
/// the test moves.
pub struct Driver {
    pub engine: Engine,
    pub clock: Arc<ManualClock>,
    out: Output,
}

impl Driver {
    pub fn new(s: &Scenario) -> Driver {
        Driver::with_keypad_excluded(s, false)
    }

    /// Like `new`, with the device's `devices.keypad_exclude` verdict set,
    /// as cabbie-devices passes it to the engine.
    pub fn with_keypad_excluded(s: &Scenario, keypad_excluded: bool) -> Driver {
        let clock = Arc::new(ManualClock::new(Instant::now()));
        let mut engine = Engine::new(config(), Arc::clone(&clock) as _);
        for &(k, v) in &s.settings {
            engine.set_setting(k, v).unwrap();
        }
        for &(f, on) in &s.features {
            engine.set_feature(f, on);
        }
        engine.set_environment(s.env.clone());
        engine.set_locks(s.numlock, s.capslock);
        let detected = match s.keyboard {
            Keyboard::Type(t) => Some(t),
            Keyboard::Pc => None,
        };
        engine.add_device(
            DEVICE,
            DeviceInfo {
                name: s.device.clone(),
                detected,
                keypad_excluded,
            },
        );
        engine.set_focus(s.focus.clone(), &mut Output::default());
        // After the focus, as `probe::run` does: the first focus resets
        // `reset = "app_change"` variables.
        for (name, value) in &s.state {
            let cfg = config();
            let id = cfg.states().find(name).unwrap();
            let v = match cfg.states().get(id).default() {
                cabbie_config::StateValue::Bool(_) => {
                    cabbie_config::StateValue::Bool(value == "true")
                }
                cabbie_config::StateValue::Str(_) => {
                    cabbie_config::StateValue::Str(value.as_str().into())
                }
            };
            engine.set_state(id, v).unwrap();
        }
        Driver {
            engine,
            clock,
            out: Output::with_capacity(64),
        }
    }

    pub fn press(&mut self, key: &str) {
        self.key(key, KeyValue::Press);
    }

    pub fn release(&mut self, key: &str) {
        self.key(key, KeyValue::Release);
    }

    pub fn tap(&mut self, key: &str) {
        self.press(key);
        self.release(key);
    }

    fn key(&mut self, key: &str, value: KeyValue) {
        let k = Key::from_name(key).unwrap_or_else(|| panic!("no key `{key}`"));
        self.engine.key(DEVICE, k, value, &mut self.out);
    }

    /// Reports pointer activity of `kind`, as cabbie-devices reports a
    /// watched pointer's frame.
    pub fn pointer(&mut self, kind: cabbie_core::PointerActivity) {
        self.engine.pointer_activity(kind, &mut self.out);
    }

    /// Moves the clock on and lets the engine resolve what is due.
    pub fn wait(&mut self, by: Duration) {
        self.clock.advance(by);
        self.engine.tick(&mut self.out);
    }

    pub fn focus(&mut self, app: &str, title: &str) {
        self.engine.set_focus(
            Focus {
                app_id: app.into(),
                wm_class: app.into(),
                title: title.into(),
            },
            &mut self.out,
        );
    }

    /// Resolves everything pending, as `cabbie test` does after a step.
    pub fn flush(&mut self) {
        self.engine.flush(&mut self.out);
    }

    /// The output since the last call, as report tokens.
    pub fn take(&mut self) -> String {
        let events: Vec<_> = self.out.drain().collect();
        probe::chords(&events).join(", ")
    }

    /// The raw events since the last call.
    pub fn take_events(&mut self) -> Vec<cabbie_core::OutEvent> {
        self.out.drain().collect()
    }

    /// A state variable's value, as `state()` prints it.
    pub fn state(&self, name: &str) -> String {
        let cfg = config();
        let id = cfg.states().find(name).unwrap();
        match &self.engine.state()[id.index()] {
            cabbie_config::StateValue::Bool(b) => b.to_string(),
            cabbie_config::StateValue::Str(s) => s.to_string(),
        }
    }
}

/// Whether left Option, held alone in `app` for `held`, has been emitted
/// before it is released (keys.md, Modifier suspend).
pub fn option_emitted_within(app: &str, held: Duration) -> bool {
    let mut d = Driver::new(&scenario(app));
    d.press("LEFTALT");
    d.wait(held);
    let before = d.take_events();
    d.release("LEFTALT");
    d.flush();
    !before.is_empty()
}

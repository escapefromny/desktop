//! Shared helpers for the engine tests.
#![allow(dead_code)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use cabbie_config::{Config, Focus, KbType, Key, Source, Sources};
use cabbie_core::probe::{self, Report, Scenario};
use cabbie_core::{
    DeviceId, DeviceInfo, Engine, KeyValue, ManualClock, OutEvent, Output, PointerActivity,
};

/// A config from `(path, text)` pairs: `settings.toml`, `groups.toml`,
/// `keymaps/…` and `modmaps/…`, the last two in the given order.
pub fn config(files: &[(&str, &str)]) -> Arc<Config> {
    let mut s = Sources::default();
    for &(path, text) in files {
        let source = Source::new(path, text);
        match path {
            "settings.toml" => s.settings = Some(source),
            "groups.toml" => s.groups = Some(source),
            p if p.starts_with("keymaps/") => s.keymaps.push(source),
            p if p.starts_with("modmaps/") => s.modmaps.push(source),
            p => panic!("unexpected test path {p}"),
        }
    }
    Arc::new(Config::from_sources(&s).unwrap_or_else(|e| panic!("config:\n{e}")))
}

/// A suspend timeout long enough that a role key stays suspended until a
/// key decides it (the default, 0 ms, emits it at once). Tests of keymap
/// lookup and actions that read the output of a held role use it.
pub const SUSPEND_MS: u64 = 10_000;

/// [`config`] with the suspend timeout set to [`SUSPEND_MS`], in the
/// given `settings.toml` (which must not set it) or a new one.
pub fn config_suspended(files: &[(&str, &str)]) -> Arc<Config> {
    let line = format!("suspend_ms = {SUSPEND_MS}\n");
    let mut owned: Vec<(String, String)> = files
        .iter()
        .map(|&(p, t)| (p.to_owned(), t.to_owned()))
        .collect();
    match owned.iter_mut().find(|(p, _)| p == "settings.toml") {
        Some((_, text)) if text.contains("[timeouts]\n") => {
            *text = text.replacen("[timeouts]\n", &format!("[timeouts]\n{line}"), 1);
        }
        Some((_, text)) => text.push_str(&format!("\n[timeouts]\n{line}")),
        None => owned.push(("settings.toml".into(), format!("[timeouts]\n{line}"))),
    }
    let borrowed: Vec<(&str, &str)> = owned
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    config(&borrowed)
}

/// One keymap file holding one keymap `name` with `when` and `map` lines.
pub fn keymap(name: &str, when: &str, map: &str) -> String {
    format!("[[keymap]]\nname = \"{name}\"\nwhen = {when}\n[keymap.map]\n{map}\n")
}

/// The groups most tests use.
pub const GROUPS: &str = "[app]\nterminals = [\"gnome-terminal\", \"kitty\"]\nremotes = [\"remmina\"]\nfilemanagers = [\"org.gnome.Nautilus\"]\n";

pub fn key(name: &str) -> Key {
    Key::from_name(name).unwrap_or_else(|| panic!("no key {name}"))
}

/// Runs `steps` in `app` with `setup` applied to the scenario.
pub fn probe_with(
    cfg: &Arc<Config>,
    app: &str,
    steps: &[&str],
    setup: impl FnOnce(&mut Scenario),
) -> Report {
    let mut s = Scenario::new(app);
    s.steps = steps.iter().map(|t| Scenario::step(t).unwrap()).collect();
    setup(&mut s);
    let report = probe::run(cfg, &s).unwrap_or_else(|e| panic!("probe: {e}"));
    for step in &report.steps {
        assert!(
            step.stuck.is_empty(),
            "stuck keys after {}: {:?}",
            step.step,
            step.stuck
        );
    }
    report
}

pub fn probe(cfg: &Arc<Config>, app: &str, steps: &[&str]) -> Report {
    probe_with(cfg, app, steps, |_| {})
}

/// The output tokens of each step.
pub fn outputs(report: &Report) -> Vec<Vec<String>> {
    report.steps.iter().map(|s| s.output.clone()).collect()
}

/// The output tokens of a one-step probe.
pub fn out1(cfg: &Arc<Config>, app: &str, step: &str) -> Vec<String> {
    probe(cfg, app, &[step]).steps[0].output.clone()
}

/// A live engine on a manual clock, for event-level tests.
pub struct Rig {
    pub engine: Engine,
    pub clock: Arc<ManualClock>,
    pub out: Output,
}

pub const KBD: DeviceId = DeviceId(1);
pub const KBD2: DeviceId = DeviceId(2);

impl Rig {
    pub fn new(cfg: &Arc<Config>) -> Rig {
        let clock = Arc::new(ManualClock::new(Instant::now()));
        let mut engine = Engine::new(Arc::clone(cfg), clock.clone());
        engine.add_device(
            KBD,
            DeviceInfo {
                name: "kbd one".into(),
                detected: Some(KbType::Apple),
                keypad_excluded: false,
            },
        );
        Rig {
            engine,
            clock,
            out: Output::with_capacity(256),
        }
    }

    pub fn focus(&mut self, app: &str) -> &mut Self {
        self.engine.set_focus(
            Focus {
                app_id: app.into(),
                wm_class: app.into(),
                title: String::new(),
            },
            &mut self.out,
        );
        self
    }

    pub fn down(&mut self, dev: DeviceId, name: &str) -> &mut Self {
        self.engine
            .key(dev, key(name), KeyValue::Press, &mut self.out);
        self
    }

    pub fn up(&mut self, dev: DeviceId, name: &str) -> &mut Self {
        self.engine
            .key(dev, key(name), KeyValue::Release, &mut self.out);
        self
    }

    pub fn repeat(&mut self, dev: DeviceId, name: &str) -> &mut Self {
        self.engine
            .key(dev, key(name), KeyValue::Repeat, &mut self.out);
        self
    }

    /// Press then release on the first keyboard.
    pub fn tap(&mut self, name: &str) -> &mut Self {
        self.down(KBD, name).up(KBD, name)
    }

    pub fn advance(&mut self, ms: u64) -> &mut Self {
        self.clock.advance(Duration::from_millis(ms));
        self
    }

    /// The output so far as chord tokens; clears it.
    pub fn take(&mut self) -> Vec<String> {
        let events: Vec<OutEvent> = self.out.drain().collect();
        probe::chords(&events)
    }

    /// The events so far as `+KEY` (press), `-KEY` (release) or `=KEY`
    /// (repeat), `*` marking a synthetic one, and `sleep(ms)` or the
    /// effect's debug form; clears them.
    pub fn take_ev(&mut self) -> Vec<String> {
        let events: Vec<OutEvent> = self.out.drain().collect();
        events.iter().map(event_text).collect()
    }

    /// Advances the clock by `ms` and ticks, as the daemon does at each
    /// deadline on the way.
    pub fn wait(&mut self, ms: u64) -> &mut Self {
        let end = self.engine.now() + Duration::from_millis(ms);
        while let Some(at) = self.engine.next_deadline().filter(|&at| at <= end) {
            let now = self.engine.now();
            if at > now {
                self.clock.advance(at - now);
            }
            self.engine.tick(&mut self.out);
            if self.engine.next_deadline() == Some(at) {
                break; // nothing resolved; avoid spinning
            }
        }
        let now = self.engine.now();
        if end > now {
            self.clock.advance(end - now);
        }
        self.engine.tick(&mut self.out);
        self
    }

    /// A physical pointer button press (or the wheel).
    pub fn pointer(&mut self) -> &mut Self {
        self.engine
            .pointer_activity(PointerActivity::Button, &mut self.out);
        self
    }

    /// Pointer motion.
    pub fn motion(&mut self) -> &mut Self {
        self.engine
            .pointer_activity(PointerActivity::Motion, &mut self.out);
        self
    }

    /// The output keys that are down, by name.
    pub fn down_now(&self) -> Vec<String> {
        self.engine.output_down().map(|k| k.to_string()).collect()
    }

    /// The raw events so far; clears them.
    pub fn take_events(&mut self) -> Vec<OutEvent> {
        self.out.drain().collect()
    }

    pub fn assert_nothing_down(&self) {
        let down: Vec<Key> = self.engine.output_down().collect();
        assert!(down.is_empty(), "output keys still down: {down:?}");
    }
}

/// One event as [`Rig::take_ev`] writes it.
pub fn event_text(e: &OutEvent) -> String {
    match e {
        OutEvent::Key { key, value, source } => {
            let sign = match value {
                KeyValue::Press => '+',
                KeyValue::Release => '-',
                KeyValue::Repeat => '=',
            };
            let star = if *source == cabbie_core::Source::Synthetic {
                "*"
            } else {
                ""
            };
            format!("{sign}{key}{star}")
        }
        OutEvent::Sleep(d) => format!("sleep({})", d.as_millis()),
        OutEvent::Effect(e) => format!("{e:?}"),
    }
}

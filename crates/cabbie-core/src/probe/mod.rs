//! `cabbie test`: what a combo does in a given context, and why.
//!
//! A [`Scenario`] sets up a context (focus, keyboard type, desktop,
//! settings, features, state, LEDs) and lists steps. [`run`] plays the
//! steps on a fresh engine with a frozen clock and returns a [`Report`],
//! whose `Display` is the documented, line-based format
//! (`docs/cabbie-test.md`).
//!
//! ```
//! use std::sync::Arc;
//! use cabbie_config::Config;
//! use cabbie_core::probe::{Scenario, run};
//!
//! let config = Arc::new(Config::default());
//! let mut s = Scenario::new("firefox");
//! s.steps.push(Scenario::step("Cmd-R").unwrap());
//! let report = run(&config, &s).unwrap();
//! assert_eq!(report.steps[0].output, ["Ctrl-R"]);
//! ```

mod format;
mod scenario;

pub use format::HEADER;
pub use scenario::{DEFAULT_DEVICE, KEYS_PREFIX, Keyboard, Scenario, Step};

use std::sync::Arc;
use std::time::Instant;

use cabbie_config::{Config, Context, KbType, Key, StateValue};

use crate::output::{OutEvent, Output};
use crate::trace::Decision;
use crate::{DeviceId, DeviceInfo, Engine, KeyValue, ManualClock};
/// `events` as the report's `output:` tokens: each non-modifier key press
/// with the modifiers down at that moment (`Ctrl-W`), each modifier key
/// pressed and released alone (`LEFTMETA`), and every pause and effect
/// (`sleep(200)`, `notify("…")`, `exec([…])`, `builtin(diagnostics)`).
pub fn chords(events: &[OutEvent]) -> Vec<String> {
    format::output(events)
}
/// One decision, resolved against the config for printing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub decision: Decision,
    /// `path:line:column "name"` of the keymap or modmap, if any.
    pub source: Option<String>,
    /// The action in config syntax, for keymap and multitap decisions.
    pub action: Option<String>,
}

/// What one step did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepReport {
    /// The step as written.
    pub step: String,
    pub lines: Vec<Line>,
    /// The output as chords and effects (`Ctrl-W`, `sleep(200)`, …).
    pub output: Vec<String>,
    /// Every output event (`+LEFTCTRL`, `-W*`, …).
    pub events: Vec<String>,
    /// Output keys still down once every input key is up (a bug).
    pub stuck: Vec<Key>,
}

/// The result of [`run`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub context: Context,
    pub kbtype: KbType,
    pub steps: Vec<StepReport>,
    /// Every state variable after the last step, by name.
    pub state: Vec<(String, StateValue)>,
}

const DEVICE: DeviceId = DeviceId(1);

/// Plays `scenario` on a fresh engine for `config`. Fails only for a
/// setting value, feature or state entry the config refuses.
pub fn run(config: &Arc<Config>, scenario: &Scenario) -> Result<Report, String> {
    let clock = Arc::new(ManualClock::new(Instant::now()));
    let mut engine = Engine::new(Arc::clone(config), clock.clone());
    for &(s, v) in &scenario.settings {
        engine.set_setting(s, v).map_err(|e| e.to_string())?;
    }
    for &(f, on) in &scenario.features {
        engine.set_feature(f, on);
    }
    engine.set_environment(scenario.env.clone());
    engine.set_locks(scenario.numlock, scenario.capslock);
    let detected = match scenario.keyboard {
        Keyboard::Type(t) => Some(t),
        Keyboard::Pc => None,
    };
    engine.add_device(
        DEVICE,
        DeviceInfo {
            name: scenario.device.clone(),
            detected,
            keypad_excluded: false,
        },
    );
    engine.set_focus(scenario.focus.clone(), &mut Output::default());
    // After the focus: the first focus is an app change, which resets
    // `reset = "app_change"` variables to their defaults.
    for (name, value) in &scenario.state {
        let id = config
            .states()
            .find(name)
            .ok_or_else(|| format!("unknown state variable `{name}`"))?;
        let v = match config.states().get(id).default() {
            StateValue::Bool(_) => StateValue::Bool(
                scenario::bool_of(value)
                    .ok_or_else(|| format!("`{name}` takes true or false, not `{value}`"))?,
            ),
            StateValue::Str(_) => StateValue::Str(value.as_str().into()),
        };
        engine.set_state(id, v).map_err(|e| format!("{e:?}"))?;
    }
    engine.set_trace(true);
    let mut steps = Vec::new();
    for step in &scenario.steps {
        let mut out = Output::with_capacity(64);
        let taps = scenario.taps.max(1);
        match step {
            Step::Combo(combo) => {
                engine.hold_combo(combo, &mut out);
                for n in 0..taps {
                    space_taps(&engine, &clock, n);
                    engine.tap_after_modmaps(DEVICE, combo.key, &mut out);
                }
                engine.flush(&mut out);
                engine.release_combo(combo, &mut out);
            }
            Step::Keys(keys) => {
                let (last, rest) = keys.split_last().expect("a step has a key");
                for &k in rest {
                    engine.key(DEVICE, k, KeyValue::Press, &mut out);
                }
                for n in 0..taps {
                    space_taps(&engine, &clock, n);
                    engine.key(DEVICE, *last, KeyValue::Press, &mut out);
                    engine.key(DEVICE, *last, KeyValue::Release, &mut out);
                }
                for &k in rest.iter().rev() {
                    engine.flush(&mut out);
                    engine.key(DEVICE, k, KeyValue::Release, &mut out);
                }
                engine.flush(&mut out);
            }
        }
        let events: Vec<OutEvent> = out.drain().collect();
        steps.push(StepReport {
            step: format::step_text(step),
            lines: format::lines(config, engine.take_trace()),
            output: format::output(&events),
            events: format::events(&events),
            stuck: engine.output_down().collect(),
        });
    }
    let state = config
        .states()
        .iter()
        .map(|(id, d)| (d.name().to_owned(), engine.state()[id.index()].clone()))
        .collect();
    Ok(Report {
        context: engine.context(),
        kbtype: engine.device_kbtype(DEVICE).expect("added above"),
        steps,
        state,
    })
}

/// Before every tap but the first, moves the clock on by `min_tap_delay`,
/// the least gap that counts as a new tap, so `--taps` counts every tap.
fn space_taps(engine: &Engine, clock: &ManualClock, tap: usize) {
    if tap > 0 {
        clock.advance(engine.timeouts_for(DEVICE).min_tap_delay);
    }
}

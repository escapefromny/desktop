//! Shared by the reverse lookup tests: the shipped tree, a live engine
//! typing on one keyboard, and answers checked against `cabbie test`.
#![allow(dead_code)]

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use cabbie_config::{Config, Feature, Focus, KbType, Key, OutputChord, Reset, Setting, StateValue};
use cabbie_core::env::Environment;
use cabbie_core::probe::{self, Keyboard, Scenario};
use cabbie_core::reverse::{self, Live};
use cabbie_core::{DeviceId, DeviceInfo, Engine, ManualClock, Output};

#[path = "../../../../tools/configs_dir.rs"]
mod configs_dir;

/// The shipped tree, `keys/` of the configs repo (`$EFNY_CONFIGS_DIR`,
/// else `configs` beside the code repo), loaded once.
pub fn shipped() -> Arc<Config> {
    static CONFIG: OnceLock<Arc<Config>> = OnceLock::new();
    Arc::clone(CONFIG.get_or_init(|| {
        let root = configs_dir::configs_dir("keys").join("keys");
        Arc::new(cabbie_config::load(&[root]).expect("the shipped tree loads"))
    }))
}

pub const KBD: DeviceId = DeviceId(7);

/// A live engine on `config` with one keyboard of type `kbtype` (`None`:
/// a PC keyboard nothing identifies) that has typed a key, so it is the
/// keyboard the engine last heard from.
pub fn engine_on(config: Arc<Config>, kbtype: Option<KbType>) -> Engine {
    let clock = Arc::new(ManualClock::new(Instant::now()));
    let mut engine = Engine::new(config, clock);
    engine.add_device(
        KBD,
        DeviceInfo {
            name: "test keyboard".into(),
            detected: kbtype,
            keypad_excluded: false,
        },
    );
    engine
}

/// [`engine_on`] the shipped tree, with an Apple keyboard.
pub fn engine() -> Engine {
    engine_on(shipped(), Some(KbType::Apple))
}

/// What the live engine looks like to `DisplayChords`.
pub fn live(engine: &Engine) -> Live {
    engine.reverse_live(Some(KBD))
}

/// Focuses `app` (as app_id and wm_class) on the live engine.
pub fn focus(engine: &mut Engine, app: &str) {
    let focus = Focus {
        app_id: app.into(),
        wm_class: app.into(),
        title: String::new(),
    };
    engine.set_focus(focus, &mut Output::default());
}

/// The desktop the engine on devpc detects.
pub fn ubuntu_gnome() -> Environment {
    Environment {
        desktop: "gnome".into(),
        distro: "ubuntu".into(),
        desktop_version: Some(49),
    }
}

/// Asks for every accelerator of `table` at once for `app`, and checks
/// each answer. Every answer that is not empty is then played with
/// `cabbie test` in the same setup, which must make exactly the
/// accelerator's chord: the notation is what `cabbie test` accepts.
#[track_caller]
pub fn check(live: &Live, app: &str, table: &[(&str, &str)]) {
    let accels: Vec<&str> = table.iter().map(|(a, _)| *a).collect();
    let got = reverse::display_chords(live, app, app, &accels);
    assert_eq!(got.len(), accels.len());
    let mut wrong = Vec::new();
    for ((accel, want), got) in table.iter().zip(&got) {
        if got != want {
            wrong.push(format!("{app}: {accel} gave {got:?}, want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    for ((accel, _), got) in table.iter().zip(&got) {
        if !got.is_empty() {
            replay(live, app, accel, got);
        }
    }
}

/// Plays `chord` with `cabbie test` in `live`'s setup for `app` and checks
/// that it makes exactly `accel`'s chord.
#[track_caller]
pub fn replay(live: &Live, app: &str, accel: &str, chord: &str) {
    let target: OutputChord = reverse::accel::parse(accel).unwrap();
    let mut s = scenario(live, app);
    s.steps.push(Scenario::step(chord).unwrap());
    let report = probe::run(&live.config, &s).unwrap();
    let typed: Vec<String> = report.steps[0]
        .output
        .iter()
        .map(|t| {
            t.parse()
                .map_or_else(|_| t.clone(), |c| typed_as(c).to_string())
        })
        .collect();
    assert_eq!(
        typed,
        [target.to_string()],
        "{app}: `cabbie test {chord}` for {accel}"
    );
}

/// `chord` as the keysym it types names its key: KEY_PRINT types `Print`,
/// as the Print Screen key (KEY_SYSRQ) does.
pub fn typed_as(chord: OutputChord) -> OutputChord {
    if chord.key == Key::PRINT {
        OutputChord {
            key: Key::SYSRQ,
            ..chord
        }
    } else {
        chord
    }
}

/// A `cabbie test` scenario with `live`'s setup, focused on `app`.
pub fn scenario(live: &Live, app: &str) -> Scenario {
    let mut s = Scenario::new(app);
    let info = live.keyboard.clone().expect("a keyboard");
    s.keyboard = info.detected.map_or(Keyboard::Pc, Keyboard::Type);
    s.device = info.name;
    s.env = live.env.clone();
    s.settings = Setting::ALL
        .iter()
        .map(|&k| (k, live.settings.get(k)))
        .collect();
    s.features = Feature::ALL
        .iter()
        .map(|&f| (f, live.features.contains(f)))
        .collect();
    s.numlock = live.numlock.unwrap_or(false);
    s.capslock = live.capslock.unwrap_or(false);
    // As the lookup does: asked about another app, the variables reset on
    // an app change are at their defaults.
    let other_app = app != live.focus_wm_class;
    s.state = live
        .config
        .states()
        .iter()
        .filter(|(_, d)| !(other_app && d.reset() == Some(Reset::AppChange)))
        .map(|(id, d)| {
            let v = match &live.state[id.index()] {
                StateValue::Bool(b) => b.to_string(),
                StateValue::Str(s) => s.to_string(),
            };
            (d.name().to_owned(), v)
        })
        .collect();
    s
}

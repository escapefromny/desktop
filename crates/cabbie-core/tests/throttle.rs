//! Throttle pacing end to end (keys.md, Output): what the engine emits,
//! scheduled by `pacing`, with the configured or default throttle.

mod common;

use std::time::Duration;

use cabbie_config::Key;
use cabbie_core::KeyValue;
use cabbie_core::pacing::{self, Step};
use common::*;

const APP: &str = "org.gnome.Calculator";

fn steps(rig: &mut Rig) -> Vec<String> {
    let events = rig.take_events();
    let mut steps = Vec::new();
    pacing::schedule(&events, rig.engine.config().throttle(), &mut steps);
    steps
        .iter()
        .map(|s| match s {
            Step::Wait(d) => format!("wait {}", d.as_millis()),
            Step::Key { key, value } => format!("{value:?} {key}"),
            Step::Effect(e) => format!("{e:?}"),
        })
        .collect()
}

#[test]
fn a_remap_is_paced_and_passthrough_is_not() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Cmd-A\" = \"Alt-B\""),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).tap("C");
    assert_eq!(steps(&mut rig), ["Press C", "Release C"]);
    rig.down(KBD, "LEFTMETA").tap("A").up(KBD, "LEFTMETA");
    assert_eq!(
        steps(&mut rig),
        [
            "wait 9",
            "Press LEFTALT",
            "wait 22",
            "Press B",
            "wait 22",
            "Release B",
            "wait 22",
            "Release LEFTALT",
            "wait 13"
        ]
    );
}

#[test]
fn the_configured_throttle_applies_and_sleep_adds_to_it() {
    let settings = "[throttle]\npre_ms = 0\npost_ms = 150\n";
    let rows = "\"Cmd-A\" = [\"X\", { sleep_ms = 100 }, \"Y\"]";
    let cfg = config_suspended(&[
        ("settings.toml", settings),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA").down(KBD, "A");
    assert_eq!(
        steps(&mut rig),
        [
            "wait 1",
            "Press X",
            "wait 152",
            "Release X",
            "wait 252",
            "Press Y",
            "wait 152",
            "Release Y",
            "wait 151"
        ]
    );
}

#[test]
fn the_daemon_loop_shape() {
    // How the output writer consumes a batch: every step in order, the
    // waits as sleeps; the total is bounded by the throttle.
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", "\"Cmd-A\" = \"F1\""))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA").down(KBD, "A");
    let events = rig.take_events();
    let mut out = Vec::with_capacity(16);
    pacing::schedule(&events, rig.engine.config().throttle(), &mut out);
    let f1 = Key::from_name("F1").unwrap();
    let slept: Duration = out
        .iter()
        .filter_map(|s| match s {
            Step::Wait(d) => Some(*d),
            _ => None,
        })
        .sum();
    // F1 is held while A is: its release comes with A's.
    assert_eq!(slept, Duration::from_millis(9 + 13));
    assert_eq!(
        out.iter()
            .filter(|s| matches!(s, Step::Key { key, value: KeyValue::Press } if *key == f1))
            .count(),
        1
    );
}

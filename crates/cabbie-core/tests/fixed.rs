//! Keys config cannot remap (keys.md, Lifecycle; inventory gap G12): F15
//! dumps diagnostics, F16 and Left Ctrl + Left Alt + Escape held for 2 s
//! are the emergency release.

mod common;

use std::time::Duration;

use cabbie_core::{DeviceInfo, EMERGENCY_HOLD, Effect, OutEvent};
use common::*;

const APP: &str = "org.gnome.Calculator";

/// A config that tries to remap all of the fixed keys.
fn cfg() -> std::sync::Arc<cabbie_config::Config> {
    let modmap =
        "[[modmap]]\nname = \"m\"\n[modmap.map]\nF15 = \"A\"\nF16 = \"B\"\nF13 = \"F16\"\n";
    let rows = "F15 = \"X\"\nF16 = \"Y\"\n\"Ctrl-Option-Esc\" = \"Z\"";
    config_suspended(&[
        ("modmaps/m.toml", modmap),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ])
}

fn effects(events: &[OutEvent]) -> Vec<Effect> {
    events
        .iter()
        .filter_map(|e| match e {
            OutEvent::Effect(e) => Some(e.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn f15_dumps_diagnostics_and_is_never_remapped() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "F15")
        .repeat(KBD, "F15")
        .up(KBD, "F15");
    assert_eq!(rig.take_ev(), ["DiagnosticsDump"]);
    rig.assert_nothing_down();
}

#[test]
fn f15_does_not_disturb_held_keys() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).down(KBD, "A").tap("F15");
    assert_eq!(rig.take_ev(), ["+A", "DiagnosticsDump"]);
    assert_eq!(rig.down_now(), ["A"]);
}

#[test]
fn f16_releases_everything_and_disables() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "A")
        .take_ev();
    rig.down(KBD, "F16");
    assert_eq!(rig.take_ev(), ["-A", "-LEFTCTRL", "EmergencyDisable"]);
    rig.repeat(KBD, "F16").up(KBD, "F16").up(KBD, "A");
    assert!(rig.take_ev().is_empty());
    rig.assert_nothing_down();
}

#[test]
fn a_key_mapped_to_f16_is_an_ordinary_key() {
    // F13 becomes F16 by modmap, and then the F16 row applies to it.
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).tap("F13");
    assert_eq!(rig.take_ev(), ["+Y*", "-Y*"]);
}

#[test]
fn the_fixed_keys_work_with_screen_focus_off() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP);
    rig.engine.set_screen_focus(false, &mut rig.out);
    rig.tap("F15").tap("F16");
    assert_eq!(rig.take_ev(), ["DiagnosticsDump", "EmergencyDisable"]);
}

#[test]
fn an_unknown_device_is_not_intercepted() {
    let mut rig = Rig::new(&cfg());
    let stranger = cabbie_core::DeviceId(9);
    rig.focus(APP).down(stranger, "F16").up(stranger, "F16");
    assert_eq!(rig.take_ev(), ["+F16", "-F16"]);
}

/// Left Ctrl, Left Alt and Escape down on `dev`, in that order.
fn chord(rig: &mut Rig, dev: cabbie_core::DeviceId) {
    rig.down(dev, "LEFTCTRL")
        .down(dev, "LEFTALT")
        .down(dev, "ESC");
}

#[test]
fn ctrl_alt_esc_held_for_two_seconds_is_the_emergency_release() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).advance(5);
    chord(&mut rig, KBD);
    let started = rig.engine.now();
    // The keys do their usual job meanwhile (here a remap to Z).
    assert_eq!(rig.take(), ["Z"]);
    assert_eq!(rig.engine.next_deadline(), Some(started + EMERGENCY_HOLD));
    rig.advance(1999);
    rig.engine.tick(&mut rig.out);
    assert!(effects(&rig.take_events()).is_empty(), "not yet");
    rig.advance(1);
    rig.engine.tick(&mut rig.out);
    let events = rig.take_events();
    assert_eq!(effects(&events), [Effect::EmergencyDisable]);
    rig.assert_nothing_down();
    assert_eq!(rig.engine.next_deadline(), None);
    // Still held: it does not fire again, and the releases do nothing.
    rig.wait(5000);
    rig.up(KBD, "ESC").up(KBD, "LEFTALT").up(KBD, "LEFTCTRL");
    assert!(rig.take_ev().is_empty());
}

#[test]
fn the_hold_is_timed_from_the_last_key_and_any_release_cancels_it() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).down(KBD, "LEFTCTRL").down(KBD, "LEFTALT");
    rig.advance(1500);
    rig.down(KBD, "ESC");
    let started = rig.engine.now();
    assert_eq!(rig.engine.next_deadline(), Some(started + EMERGENCY_HOLD));
    rig.advance(1000).up(KBD, "ESC");
    assert_eq!(rig.engine.next_deadline(), None);
    rig.wait(3000);
    assert!(effects(&rig.take_events()).is_empty());
    // Pressing Escape again starts a new hold.
    rig.down(KBD, "ESC").wait(2000);
    assert_eq!(effects(&rig.take_events()), [Effect::EmergencyDisable]);
}

#[test]
fn right_ctrl_or_right_alt_do_not_count() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "RIGHTCTRL")
        .down(KBD, "LEFTALT")
        .down(KBD, "ESC");
    rig.up(KBD, "RIGHTCTRL").up(KBD, "LEFTALT");
    rig.down(KBD, "LEFTCTRL").down(KBD, "RIGHTALT").wait(2500);
    assert!(effects(&rig.take_events()).is_empty());
}

#[test]
fn the_three_keys_must_be_on_one_keyboard() {
    let mut rig = Rig::new(&cfg());
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Apple),
            keypad_excluded: false,
        },
    );
    rig.focus(APP)
        .down(KBD, "LEFTCTRL")
        .down(KBD, "LEFTALT")
        .down(KBD2, "ESC");
    assert_eq!(rig.engine.next_deadline(), None);
    rig.down(KBD2, "LEFTCTRL").down(KBD2, "LEFTALT");
    assert!(rig.engine.next_deadline().is_some());
    // A release on the other keyboard does not cancel it.
    rig.up(KBD, "LEFTCTRL");
    assert!(rig.engine.next_deadline().is_some());
}

#[test]
fn unplugging_the_keyboard_cancels_the_hold() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP);
    chord(&mut rig, KBD);
    rig.engine.remove_device(KBD, &mut rig.out);
    assert_eq!(rig.engine.next_deadline(), None);
    rig.clock.advance(Duration::from_secs(3));
    rig.engine.tick(&mut rig.out);
    assert!(effects(&rig.take_events()).is_empty());
    rig.assert_nothing_down();
}

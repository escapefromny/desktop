//! The diagnostics double tap (keys.md, Lifecycle) on a manual clock:
//! double-tapping Shift-Option-Cmd-I emits the `diagnostics` builtin, and
//! a single tap passes through as Shift-Alt-Ctrl-I (written here in the
//! probe's order, Ctrl-Alt-Shift-I).

mod common;

use cabbie_config::Builtin;
use cabbie_core::{DIAGNOSTICS_COMBO, DeviceInfo, Effect, OutEvent};
use common::*;

const APP: &str = "org.gnome.Calculator";
const DIAG: &str = "Builtin(Diagnostics)";

/// The default `tap_interval` and `min_tap_delay`.
const TAP_INTERVAL: u64 = 250;
const MIN_TAP_DELAY: u64 = 70;

fn rig_for(files: &[(&str, &str)]) -> Rig {
    let mut rig = Rig::new(&config(files));
    rig.focus(APP);
    rig
}

fn rig() -> Rig {
    rig_for(&[])
}

/// Shift, Option and Cmd go down on the first keyboard.
fn hold_mods(rig: &mut Rig) -> &mut Rig {
    rig.down(KBD, "LEFTSHIFT")
        .down(KBD, "LEFTALT")
        .down(KBD, "LEFTMETA")
}

fn release_mods(rig: &mut Rig) -> &mut Rig {
    rig.up(KBD, "LEFTMETA")
        .up(KBD, "LEFTALT")
        .up(KBD, "LEFTSHIFT")
}

fn effects(rig: &mut Rig) -> Vec<Effect> {
    rig.take_events()
        .into_iter()
        .filter_map(|e| match e {
            OutEvent::Effect(e) => Some(e),
            _ => None,
        })
        .collect()
}

#[test]
fn the_combo_is_the_one_the_spec_names() {
    assert_eq!(DIAGNOSTICS_COMBO, "Shift-Option-Cmd-I");
}

#[test]
fn a_single_tap_passes_through_at_once() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I");
    assert_eq!(rig.take(), ["Ctrl-Alt-Shift-I"]);
    release_mods(&mut rig);
    rig.wait(TAP_INTERVAL * 2);
    assert!(effects(&mut rig).is_empty(), "a single tap is only a tap");
    rig.assert_nothing_down();
}

#[test]
fn a_double_tap_emits_the_builtin_and_swallows_the_second_tap() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I").take();
    rig.advance(MIN_TAP_DELAY).down(KBD, "I");
    let events = rig.take_ev();
    assert!(events.contains(&DIAG.to_string()), "{events:?}");
    assert!(!events.iter().any(|e| e.starts_with("+I")), "{events:?}");
    rig.up(KBD, "I");
    assert!(
        !rig.take_ev().iter().any(|e| e.contains('I')),
        "release swallowed"
    );
    release_mods(&mut rig);
    rig.assert_nothing_down();
}

#[test]
fn the_builtin_is_the_diagnostics_effect() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I").advance(TAP_INTERVAL).tap("I");
    assert_eq!(
        effects(&mut rig),
        [Effect::Builtin(Builtin::Diagnostics)],
        "a tap exactly tap_interval later still counts"
    );
}

#[test]
fn letting_go_of_the_modifiers_between_taps_still_counts() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I");
    release_mods(&mut rig).advance(100);
    hold_mods(&mut rig).tap("I");
    assert_eq!(effects(&mut rig), [Effect::Builtin(Builtin::Diagnostics)]);
}

#[test]
fn a_second_tap_after_the_interval_is_a_new_first_tap() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I").take();
    rig.advance(TAP_INTERVAL + 1).tap("I");
    // The modifiers are still down from the first tap.
    assert_eq!(rig.take(), ["I"], "passes through");
    rig.advance(MIN_TAP_DELAY).tap("I");
    assert_eq!(effects(&mut rig), [Effect::Builtin(Builtin::Diagnostics)]);
}

#[test]
fn a_tap_sooner_than_min_tap_delay_does_not_count() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I").take();
    rig.advance(MIN_TAP_DELAY - 1).tap("I");
    // The modifiers are still down from the first tap.
    assert_eq!(rig.take(), ["I"], "passes through");
    // The first tap still stands.
    rig.advance(1).tap("I");
    assert_eq!(effects(&mut rig), [Effect::Builtin(Builtin::Diagnostics)]);
}

#[test]
fn another_key_in_between_starts_over() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I").advance(MIN_TAP_DELAY).tap("J");
    rig.advance(MIN_TAP_DELAY).tap("I");
    let events = rig.take_ev();
    assert!(!events.contains(&DIAG.to_string()), "{events:?}");
    rig.advance(MIN_TAP_DELAY).tap("I");
    assert_eq!(effects(&mut rig), [Effect::Builtin(Builtin::Diagnostics)]);
}

#[test]
fn a_keymap_entry_between_the_taps_starts_over() {
    let mut rig = rig_for(&[("keymaps/t.toml", &keymap("t", "{}", "\"Cmd-J\" = \"F9\""))]);
    hold_mods(&mut rig).tap("I");
    rig.up(KBD, "LEFTSHIFT").up(KBD, "LEFTALT");
    rig.advance(MIN_TAP_DELAY).tap("J");
    rig.down(KBD, "LEFTSHIFT").down(KBD, "LEFTALT");
    rig.advance(MIN_TAP_DELAY).tap("I");
    let events = rig.take_ev();
    assert!(!events.contains(&DIAG.to_string()), "{events:?}");
}

#[test]
fn other_modifiers_are_not_the_combo() {
    let mut rig = rig();
    rig.down(KBD, "LEFTALT").down(KBD, "LEFTMETA");
    rig.tap("I").advance(MIN_TAP_DELAY).tap("I");
    assert!(effects(&mut rig).is_empty(), "Option-Cmd-I");
    rig.down(KBD, "LEFTSHIFT").down(KBD, "LEFTCTRL");
    rig.tap("I").advance(MIN_TAP_DELAY).tap("I");
    assert!(effects(&mut rig).is_empty(), "Ctrl-Shift-Option-Cmd-I");
}

#[test]
fn taps_on_two_keyboards_do_not_add_up() {
    let mut rig = rig();
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Apple),
            keypad_excluded: false,
        },
    );
    hold_mods(&mut rig).tap("I");
    release_mods(&mut rig);
    for m in ["LEFTSHIFT", "LEFTALT", "LEFTMETA"] {
        rig.down(KBD2, m);
    }
    rig.advance(MIN_TAP_DELAY).down(KBD2, "I").up(KBD2, "I");
    assert!(effects(&mut rig).is_empty());
}

#[test]
fn a_keymap_entry_for_the_combo_wins() {
    let rows = "\"Shift-Option-Cmd-I\" = \"F9\"";
    let mut rig = rig_for(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    hold_mods(&mut rig).tap("I").advance(MIN_TAP_DELAY).tap("I");
    let events = rig.take_ev();
    assert!(!events.contains(&DIAG.to_string()), "{events:?}");
    assert_eq!(events.iter().filter(|e| e.starts_with("+F9")).count(), 2);
}

#[test]
fn a_reload_drops_a_first_tap() {
    let mut rig = rig();
    hold_mods(&mut rig).tap("I");
    rig.engine.set_config(config(&[]));
    rig.advance(MIN_TAP_DELAY).tap("I");
    assert!(effects(&mut rig).is_empty());
}

#[test]
fn with_screen_focus_off_the_taps_pass_through() {
    let mut rig = rig();
    rig.engine.set_screen_focus(false, &mut rig.out);
    hold_mods(&mut rig).tap("I").advance(MIN_TAP_DELAY).tap("I");
    let events = rig.take_ev();
    assert!(!events.contains(&DIAG.to_string()), "{events:?}");
    assert_eq!(events.iter().filter(|e| *e == "+I").count(), 2);
}

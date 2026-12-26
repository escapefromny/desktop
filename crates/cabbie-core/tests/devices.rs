//! Several keyboards: roles tracked per device and merged on the output,
//! device removal, keyboard type re-resolution, unknown devices and
//! screen focus.

mod common;

use cabbie_config::{KbType, Key, Setting, SettingValue};
use cabbie_core::{DeviceId, DeviceInfo, OutEvent, Source};
use common::*;

const APP: &str = "org.gnome.Calculator";

fn two_keyboards(cfg: &std::sync::Arc<cabbie_config::Config>) -> Rig {
    let mut rig = Rig::new(cfg);
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd two".into(),
            detected: Some(KbType::Windows),
            keypad_excluded: false,
        },
    );
    rig.focus(APP);
    rig
}

#[test]
fn each_keyboard_uses_its_own_role_table() {
    let cfg = config(&[]);
    let mut rig = two_keyboards(&cfg);
    // LEFTALT is Option on the Apple keyboard and Cmd on the Windows one.
    rig.down(KBD, "LEFTALT").tap("C").up(KBD, "LEFTALT");
    rig.down(KBD2, "LEFTALT")
        .down(KBD2, "C")
        .up(KBD2, "C")
        .up(KBD2, "LEFTALT");
    assert_eq!(rig.take(), ["Alt-C", "Ctrl-C"]);
    assert_eq!(rig.engine.device_kbtype(KBD2), Some(KbType::Windows));
}

#[test]
fn a_role_on_one_keyboard_modifies_a_key_on_the_other() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Shift-Cmd-T\" = \"F7\""),
    )]);
    let mut rig = two_keyboards(&cfg);
    // Cmd on the Apple keyboard, Shift on the Windows one, T on either.
    rig.down(KBD, "LEFTMETA").down(KBD2, "LEFTSHIFT");
    rig.down(KBD2, "T").up(KBD2, "T");
    rig.up(KBD, "LEFTMETA").up(KBD2, "LEFTSHIFT");
    assert_eq!(rig.take(), ["F7"]);
    rig.assert_nothing_down();
}

#[test]
fn a_modifier_held_on_both_keyboards_stays_down_until_both_release() {
    let cfg = config(&[]);
    let mut rig = two_keyboards(&cfg);
    rig.down(KBD, "LEFTMETA").down(KBD, "C");
    // LEFTALT is Cmd on the Windows keyboard: both Cmds emit LEFTCTRL.
    rig.down(KBD2, "LEFTALT").down(KBD2, "C");
    rig.up(KBD, "C").up(KBD, "LEFTMETA");
    let down: Vec<Key> = rig.engine.output_down().collect();
    // The output has one C: the first release lifts it. The Ctrl stays.
    assert_eq!(down, [Key::LEFTCTRL], "KBD2's Cmd still holds Ctrl");
    rig.up(KBD2, "C").up(KBD2, "LEFTALT");
    assert_eq!(rig.take(), ["Ctrl-C", "Ctrl-C"]);
    rig.assert_nothing_down();
}

#[test]
fn removing_a_keyboard_releases_its_keys_without_taps() {
    let cfg = config_suspended(&[]);
    let mut rig = two_keyboards(&cfg);
    rig.down(KBD2, "LEFTCTRL"); // suspended role: nothing out yet
    rig.engine.remove_device(KBD2, &mut rig.out);
    assert!(rig.take().is_empty(), "no lone tap for a dropped key");
    rig.down(KBD, "LEFTMETA").down(KBD, "C");
    rig.engine.remove_device(KBD, &mut rig.out);
    assert_eq!(rig.take(), ["Ctrl-C"]);
    rig.assert_nothing_down();
    assert_eq!(rig.engine.device_kbtype(KBD), None);
    // Its later events are unknown and pass through.
    rig.tap("LEFTMETA");
    assert_eq!(rig.take(), ["LEFTMETA"]);
}

#[test]
fn an_unknown_device_passes_through() {
    let cfg = config(&[("keymaps/t.toml", &keymap("t", "{}", "\"Cmd-C\" = \"F1\""))]);
    let mut rig = Rig::new(&cfg);
    let stranger = DeviceId(99);
    rig.focus(APP)
        .down(stranger, "LEFTMETA")
        .down(stranger, "C");
    rig.up(stranger, "C").up(stranger, "LEFTMETA");
    assert_eq!(rig.take(), ["Super-C"]);
}

#[test]
fn screen_focus_off_passes_everything_through() {
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", "\"Cmd-C\" = \"F1\""))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig.engine.set_screen_focus(false, &mut rig.out);
    rig.down(KBD, "LEFTMETA").tap("C").up(KBD, "LEFTMETA");
    let events = rig.take_events();
    assert_eq!(events.len(), 4);
    assert!(events.iter().all(|e| matches!(
        e,
        OutEvent::Key {
            source: Source::Passthrough,
            ..
        }
    )));
    assert_eq!(cabbie_core::probe::chords(&events), ["Super-C"]);
    rig.engine.set_screen_focus(true, &mut rig.out);
    rig.down(KBD, "LEFTMETA").tap("C").up(KBD, "LEFTMETA");
    assert_eq!(rig.take(), ["F1"]);
}

#[test]
fn a_kbtype_setting_re_resolves_every_keyboard() {
    let cfg = config(&[]);
    let mut rig = two_keyboards(&cfg);
    rig.engine
        .set_setting(Setting::KbtypeOverride, SettingValue::Choice("ibm"))
        .unwrap();
    assert_eq!(rig.engine.device_kbtype(KBD), Some(KbType::Ibm));
    assert_eq!(rig.engine.device_kbtype(KBD2), Some(KbType::Ibm));
    // On IBM, Alt is Cmd.
    rig.down(KBD, "LEFTALT").tap("C").up(KBD, "LEFTALT");
    assert_eq!(rig.take(), ["Ctrl-C"]);
}

#[test]
fn a_bad_setting_value_is_refused() {
    let cfg = config(&[]);
    let mut rig = Rig::new(&cfg);
    assert!(
        rig.engine
            .set_setting(Setting::MultiLang, SettingValue::Choice("ibm"))
            .is_err()
    );
}

#[test]
fn a_second_press_without_release_is_ignored() {
    let cfg = config(&[]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "A").down(KBD, "A").up(KBD, "A");
    assert_eq!(rig.take(), ["A"]);
    // A release of a key cabbie never saw go down is dropped.
    rig.up(KBD, "B");
    assert!(rig.take().is_empty());
}

//! Keypad exclusion (keys.md, Devices): a device named in
//! `devices.keypad_exclude` gets no modmap on its keypad keys, and keeps
//! every other modmap, keymap and role.

mod common;

use cabbie_config::KbType;
use cabbie_core::DeviceInfo;
use common::*;

const APP: &str = "org.gnome.Calculator";

fn modmap(map: &str) -> String {
    format!("[[modmap]]\nname = \"m\"\n[modmap.map]\n{map}\n")
}

/// A rig whose second keyboard, KBD2, is keypad-excluded.
fn rig(files: &[(&str, &str)]) -> Rig {
    let cfg = config(files);
    let mut rig = Rig::new(&cfg);
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd two".into(),
            detected: Some(KbType::Apple),
            keypad_excluded: true,
        },
    );
    rig.focus(APP);
    rig
}

fn tap(rig: &mut Rig, dev: cabbie_core::DeviceId, name: &str) -> Vec<String> {
    rig.down(dev, name).up(dev, name).take()
}

#[test]
fn keypad_keys_skip_modmaps_only_on_the_excluded_device() {
    let mut rig = rig(&[("modmaps/m.toml", &modmap("KP1 = \"1\"\nKP2 = \"2\""))]);
    assert_eq!(tap(&mut rig, KBD, "KP1"), ["1"]);
    assert_eq!(tap(&mut rig, KBD2, "KP1"), ["KP1"]);
    assert_eq!(tap(&mut rig, KBD2, "KP2"), ["KP2"]);
    assert_eq!(tap(&mut rig, KBD, "KP2"), ["2"]);
    rig.assert_nothing_down();
}

#[test]
fn every_keypad_key_is_excluded() {
    let keys = [
        "KP0",
        "KP9",
        "KPENTER",
        "KPDOT",
        "KPPLUS",
        "KPMINUS",
        "KPASTERISK",
        "KPSLASH",
        "KPEQUAL",
        "KPPLUSMINUS",
        "KPCOMMA",
        "KPJPCOMMA",
        "KPLEFTPAREN",
        "KPRIGHTPAREN",
    ];
    let map: String = keys.iter().map(|k| format!("{k} = \"F13\"\n")).collect();
    let mut rig = rig(&[("modmaps/m.toml", &modmap(&map))]);
    for k in keys {
        assert_eq!(tap(&mut rig, KBD, k), ["F13"], "{k} on the plain keyboard");
        assert_eq!(tap(&mut rig, KBD2, k), [k], "{k} on the excluded one");
    }
}

#[test]
fn other_keys_keep_their_modmaps_on_the_excluded_device() {
    // NUMLOCK sits on the keypad but is not a keypad key.
    let mut rig = rig(&[(
        "modmaps/m.toml",
        &modmap("NUMLOCK = \"F13\"\nF14 = \"F1\"\n1 = \"KP1\""),
    )]);
    assert_eq!(tap(&mut rig, KBD2, "NUMLOCK"), ["F13"]);
    assert_eq!(tap(&mut rig, KBD2, "F14"), ["F1"]);
    // A key mapped *to* a keypad key is mapped: only the input key counts.
    assert_eq!(tap(&mut rig, KBD2, "1"), ["KP1"]);
}

#[test]
fn multipurpose_modmaps_on_keypad_keys_are_skipped_too() {
    let mp = "[[multipurpose]]\nname = \"enter\"\n[multipurpose.map]\n\
              KPENTER = { tap = \"ESC\", hold = \"Cmd\" }\n";
    let mut rig = rig(&[("modmaps/m.toml", mp)]);
    assert_eq!(tap(&mut rig, KBD, "KPENTER"), ["ESC"]);
    assert_eq!(tap(&mut rig, KBD2, "KPENTER"), ["KPENTER"]);
    // Held with another key: no Cmd role on the excluded device.
    rig.down(KBD2, "KPENTER").down(KBD2, "C").up(KBD2, "C");
    rig.up(KBD2, "KPENTER");
    assert_eq!(rig.take_ev(), ["+KPENTER", "+C", "-C", "-KPENTER"]);
    rig.assert_nothing_down();
}

#[test]
fn keymaps_still_apply_to_keypad_keys_on_the_excluded_device() {
    let mut rig = rig(&[
        ("modmaps/m.toml", &modmap("KP1 = \"1\"")),
        (
            "keymaps/k.toml",
            &keymap("k", "{}", "KP1 = \"F2\"\n1 = \"F3\""),
        ),
    ]);
    assert_eq!(tap(&mut rig, KBD, "KP1"), ["F3"]);
    assert_eq!(tap(&mut rig, KBD2, "KP1"), ["F2"]);
}

#[test]
fn re_adding_a_device_changes_its_exclusion() {
    let mut rig = rig(&[("modmaps/m.toml", &modmap("KP1 = \"1\""))]);
    assert_eq!(tap(&mut rig, KBD2, "KP1"), ["KP1"]);
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd two".into(),
            detected: Some(KbType::Apple),
            keypad_excluded: false,
        },
    );
    assert_eq!(tap(&mut rig, KBD2, "KP1"), ["1"]);
    rig.engine.add_device(
        KBD,
        DeviceInfo {
            name: "kbd one".into(),
            detected: Some(KbType::Apple),
            keypad_excluded: true,
        },
    );
    assert_eq!(tap(&mut rig, KBD, "KP1"), ["KP1"]);
}

//! Modmaps: plain key targets, role and raw targets, tap-and-hold keys,
//! first-wins order, per-key `when` parts and device scoping.

mod common;

use cabbie_core::{DeviceInfo, KeyValue};
use common::*;

const APP: &str = "org.gnome.Calculator";

fn modmap(name: &str, when: &str, map: &str) -> String {
    format!("[[modmap]]\nname = \"{name}\"\nwhen = {when}\n[modmap.map]\n{map}\n")
}

fn multipurpose(name: &str, when: &str, map: &str) -> String {
    format!("[[multipurpose]]\nname = \"{name}\"\nwhen = {when}\n[multipurpose.map]\n{map}\n")
}

#[test]
fn a_plain_target_replaces_the_key_before_roles_and_keymaps() {
    let cfg = config(&[
        (
            "modmaps/m.toml",
            &modmap("m", "{}", "KP1 = \"F1\"\nF14 = \"Cmd\""),
        ),
        ("keymaps/k.toml", &keymap("k", "{}", "F1 = \"F2\"")),
    ]);
    let r = probe(&cfg, APP, &["keys:KP1", "keys:F14+C", "keys:F14"]);
    assert_eq!(outputs(&r), [vec!["F2"], vec!["Ctrl-C"], vec!["LEFTCTRL"]]);
    let shown = r.to_string();
    assert!(
        shown.contains("  modmap: modmaps/m.toml:1:1 \"m\": KP1 -> F1\n"),
        "{shown}"
    );
    assert!(shown.contains(": F14 -> role Cmd\n"), "{shown}");
}

#[test]
fn a_key_mapped_to_a_modifier_key_takes_that_keys_role() {
    let cfg = config(&[(
        "modmaps/m.toml",
        &modmap("m", "{}", "CAPSLOCK = \"LEFTCTRL\""),
    )]);
    // On an Apple keyboard LEFTCTRL is the Ctrl role, which emits Super.
    assert_eq!(out1(&cfg, APP, "keys:CAPSLOCK+C"), ["Super-C"]);
}

#[test]
fn a_raw_target_goes_out_as_itself_in_every_context() {
    let cfg = config(&[
        ("groups.toml", GROUPS),
        (
            "modmaps/m.toml",
            &modmap("m", "{}", "CAPSLOCK = { raw = \"LEFTCTRL\" }"),
        ),
    ]);
    for app in [APP, "kitty", "remmina"] {
        let r = probe(&cfg, app, &["keys:CAPSLOCK+C", "keys:CAPSLOCK"]);
        assert_eq!(outputs(&r), [vec!["Ctrl-C"], vec!["LEFTCTRL"]], "{app}");
        assert_eq!(r.steps[0].events, ["+LEFTCTRL", "+C", "-C", "-LEFTCTRL"]);
    }
}

#[test]
fn the_first_modmap_that_maps_the_key_wins() {
    let cfg = config(&[
        (
            "modmaps/10.toml",
            &modmap("off", "{ app = \"nope\" }", "KP1 = \"F1\""),
        ),
        ("modmaps/20.toml", &modmap("first", "{}", "KP1 = \"F2\"")),
        (
            "modmaps/30.toml",
            &modmap("second", "{}", "KP1 = \"F3\"\nKP2 = \"F4\""),
        ),
    ]);
    let r = probe(&cfg, APP, &["keys:KP1", "keys:KP2"]);
    assert_eq!(outputs(&r), [["F2"], ["F4"]]);
}

#[test]
fn numlock_is_checked_per_key_without_a_cache_rebuild() {
    let cfg = config(&[(
        "modmaps/m.toml",
        &modmap("pad", "{ numlock = false }", "KP1 = \"END\""),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.engine.set_locks(false, false);
    rig.focus(APP).tap("KP1");
    let before = rig.engine.context_evaluations();
    rig.engine.set_locks(true, false);
    rig.tap("KP1");
    assert_eq!(rig.take(), ["END", "KP1"]);
    assert_eq!(
        rig.engine.context_evaluations(),
        before,
        "LEDs never re-run `when`"
    );
}

#[test]
fn a_device_scoped_modmap_applies_to_that_keyboard_only() {
    let cfg = config(&[(
        "modmaps/m.toml",
        &modmap("m", "{ device = \"kbd two\" }", "KP1 = \"F1\""),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd two".into(),
            detected: None,
            keypad_excluded: false,
        },
    );
    rig.focus(APP).tap("KP1").down(KBD2, "KP1").up(KBD2, "KP1");
    assert_eq!(rig.take(), ["KP1", "F1"]);
}

#[test]
fn tap_and_hold_taps_when_released_alone() {
    let mp = multipurpose("caps", "{}", "CAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }");
    let cfg = config(&[("modmaps/m.toml", &mp)]);
    let r = probe(&cfg, APP, &["keys:CAPSLOCK"]);
    assert_eq!(outputs(&r), [["ESC"]]);
    assert!(
        r.to_string().contains(": CAPSLOCK -> ESC\n"),
        "{}",
        r.to_string()
    );
}

#[test]
fn tap_and_hold_holds_when_another_key_goes_down() {
    let mp = multipurpose(
        "caps",
        "{}",
        "CAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }\nENTER = { tap = \"ENTER\", hold = \"RIGHTCTRL\" }\nTAB = { tap = \"TAB\", hold = { raw = \"LEFTALT\" } }",
    );
    let cfg = config(&[("modmaps/m.toml", &mp)]);
    let r = probe(
        &cfg,
        APP,
        &["keys:CAPSLOCK+C", "keys:ENTER+C", "keys:TAB+C"],
    );
    assert_eq!(outputs(&r), [["Ctrl-C"], ["Super-C"], ["Alt-C"]]);
}

#[test]
fn tap_and_hold_resolves_as_hold_at_its_timeout() {
    let mp = multipurpose(
        "caps",
        "{}",
        "CAPSLOCK = { tap = \"ESC\", hold = \"LEFTSHIFT\" }",
    );
    let settings = "[timeouts]\nmultipurpose_ms = 300\n";
    let cfg = config(&[("settings.toml", settings), ("modmaps/m.toml", &mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "CAPSLOCK");
    let deadline = rig.engine.next_deadline().expect("pending");
    assert_eq!(
        deadline - rig.engine.now(),
        std::time::Duration::from_millis(300)
    );
    rig.advance(299);
    rig.engine.tick(&mut rig.out);
    assert!(rig.take().is_empty(), "not yet");
    rig.advance(1);
    rig.engine.tick(&mut rig.out);
    assert_eq!(rig.engine.next_deadline(), None);
    rig.up(KBD, "CAPSLOCK");
    // The hold is a Shift role released with no key: a lone Shift tap.
    assert_eq!(rig.take(), ["LEFTSHIFT"]);
    rig.assert_nothing_down();
}

#[test]
fn tap_and_hold_with_a_plain_hold_key() {
    let mp = multipurpose("enter", "{}", "ENTER = { tap = \"ENTER\", hold = \"F5\" }");
    let cfg = config(&[("modmaps/m.toml", &mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "ENTER").tap("A").up(KBD, "ENTER");
    assert_eq!(rig.take(), ["F5", "A"]);
    rig.assert_nothing_down();
}

#[test]
fn a_repeat_of_a_passed_key_repeats_its_output() {
    let cfg = config(&[("modmaps/m.toml", &modmap("m", "{}", "KP1 = \"F1\""))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP)
        .down(KBD, "KP1")
        .repeat(KBD, "KP1")
        .up(KBD, "KP1");
    assert_eq!(rig.take(), ["F1", "repeat(F1)"]);
    // A repeat of a key nothing knows about is dropped.
    rig.engine
        .key(KBD, key("A"), KeyValue::Repeat, &mut rig.out);
    assert!(rig.take().is_empty());
}

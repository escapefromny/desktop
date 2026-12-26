//! Letting go of the output (keys.md, Output, Lifecycle, Screen focus;
//! Errors and edge cases): release_all, a focus change mid-chord, a
//! screen-focus transition and a keyboard unplugged mid-chord.

mod common;

use cabbie_config::Focus;
use common::*;

const APP: &str = "org.gnome.Calculator";

fn cfg() -> std::sync::Arc<cabbie_config::Config> {
    let rows = "\"Cmd-J\" = \"Ctrl-Right\"\n\"Cmd-Tab\" = { bind = \"Alt-Tab\" }\n\"Cmd-Q\" = { multitap = [\"F1\", \"F2\"] }";
    config(&[("keymaps/t.toml", &keymap("t", "{}", rows))])
}

/// Cmd held (resumed: Ctrl down), A held through the defaults.
fn holding() -> Rig {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).down(KBD, "LEFTMETA").down(KBD, "A");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL", "+A"]);
    rig
}

#[test]
fn release_all_lifts_everything_and_forgets_the_held_keys() {
    let mut rig = holding();
    rig.engine.release_all(&mut rig.out);
    assert_eq!(
        rig.take_ev(),
        ["-A", "-LEFTCTRL"],
        "keys first, then modifiers"
    );
    rig.assert_nothing_down();
    rig.up(KBD, "A").repeat(KBD, "A").up(KBD, "LEFTMETA");
    assert!(
        rig.take_ev().is_empty(),
        "releases of forgotten keys do nothing"
    );
    rig.tap("C");
    assert_eq!(rig.take_ev(), ["+C", "-C"], "Cmd is no longer held");
}

#[test]
fn release_all_drops_a_bind_a_chord_and_a_pending_multitap() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "TAB")
        .take_ev();
    rig.engine.release_all(&mut rig.out);
    assert_eq!(rig.take_ev(), ["-TAB", "-LEFTALT"]);
    rig.down(KBD, "LEFTMETA").tap("Q").take_ev();
    assert!(rig.engine.next_deadline().is_some());
    rig.engine.release_all(&mut rig.out);
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
    assert_eq!(rig.engine.next_deadline(), None);
    rig.wait(1000);
    assert!(rig.take_ev().is_empty(), "the multitap never fires");
}

#[test]
fn release_all_with_nothing_down_emits_nothing() {
    let mut rig = Rig::new(&cfg());
    rig.engine.release_all(&mut rig.out);
    assert!(rig.take_ev().is_empty());
}

#[test]
fn an_app_change_mid_chord_releases_the_output() {
    let mut rig = holding();
    rig.focus("firefox");
    assert_eq!(rig.take_ev(), ["-A", "-LEFTCTRL"]);
    rig.repeat(KBD, "A").up(KBD, "A");
    assert!(rig.take_ev().is_empty(), "A now drives nothing");
    // Cmd is still held: the next key brings Ctrl back down with it.
    rig.tap("C");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL", "+C", "-C"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"], "no lone tap after the change");
    rig.assert_nothing_down();
}

#[test]
fn an_app_id_change_alone_counts_as_an_app_change() {
    let mut rig = holding();
    let focus = Focus {
        app_id: "other".into(),
        wm_class: APP.into(),
        title: String::new(),
    };
    rig.engine.set_focus(focus, &mut rig.out);
    assert_eq!(rig.take_ev(), ["-A", "-LEFTCTRL"]);
}

#[test]
fn a_title_change_releases_nothing() {
    let mut rig = holding();
    let focus = Focus {
        app_id: APP.into(),
        wm_class: APP.into(),
        title: "Untitled".into(),
    };
    rig.engine.set_focus(focus, &mut rig.out);
    assert!(rig.take_ev().is_empty());
    assert_eq!(rig.down_now(), ["LEFTCTRL", "A"]);
}

#[test]
fn an_app_change_mid_bind_releases_alt_and_drops_the_bind() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).down(KBD, "LEFTMETA").tap("TAB").take_ev();
    rig.focus("firefox");
    assert_eq!(rig.take_ev(), ["-LEFTALT"]);
    rig.up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty());
    rig.assert_nothing_down();
}

#[test]
fn an_app_change_mid_chord_releases_the_held_chord() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "J")
        .take_ev();
    rig.focus("firefox");
    assert_eq!(rig.take_ev(), ["-RIGHT", "-LEFTCTRL"]);
    rig.up(KBD, "J").up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty());
    rig.assert_nothing_down();
}

#[test]
fn pointer_activity_after_an_app_change_brings_a_held_role_back() {
    let mut rig = holding();
    rig.focus("firefox").take_ev();
    rig.pointer();
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
}

#[test]
fn a_screen_focus_transition_releases_everything_both_ways() {
    let mut rig = holding();
    rig.engine.set_screen_focus(false, &mut rig.out);
    assert_eq!(rig.take_ev(), ["-A", "-LEFTCTRL"]);
    assert!(!rig.engine.screen_focus());
    // While off, keys pass through untouched.
    rig.down(KBD, "LEFTMETA").down(KBD, "B");
    assert_eq!(rig.take_ev(), ["+LEFTMETA", "+B"]);
    rig.engine.set_screen_focus(true, &mut rig.out);
    assert_eq!(rig.take_ev(), ["-B", "-LEFTMETA"]);
    rig.up(KBD, "B").up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty());
    rig.assert_nothing_down();
}

#[test]
fn setting_the_same_screen_focus_again_releases_nothing() {
    let mut rig = holding();
    rig.engine.set_screen_focus(true, &mut rig.out);
    assert!(rig.take_ev().is_empty());
    assert_eq!(rig.down_now(), ["LEFTCTRL", "A"]);
}

#[test]
fn unplugging_the_keyboard_mid_chord_releases_its_keys() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "J")
        .take_ev();
    rig.engine.remove_device(KBD, &mut rig.out);
    assert_eq!(rig.take_ev(), ["-RIGHT*", "-LEFTCTRL"]);
    rig.assert_nothing_down();
    rig.up(KBD, "J");
    assert!(rig.take_ev().is_empty());
}

#[test]
fn unplugging_one_of_two_keyboards_keeps_the_others_keys() {
    let mut rig = Rig::new(&cfg());
    rig.engine.add_device(
        KBD2,
        cabbie_core::DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Apple),
            keypad_excluded: false,
        },
    );
    rig.focus(APP)
        .down(KBD2, "LEFTMETA")
        .down(KBD, "A")
        .take_ev();
    rig.engine.remove_device(KBD2, &mut rig.out);
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
    assert_eq!(rig.down_now(), ["A"]);
    rig.up(KBD, "A");
    rig.assert_nothing_down();
}

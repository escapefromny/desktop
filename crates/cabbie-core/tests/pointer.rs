//! Pointer awareness (keys.md, Pointer awareness): pointer activity
//! resumes suspended modifiers at once, and a modifier pressed within the
//! recency window after pointer activity is emitted at once. The click
//! itself goes through the pointer device, which cabbie does not grab; what
//! matters is which output modifiers are down when it lands.

mod common;

use common::*;

const FIREFOX: &str = "firefox";

/// Every role suspended for 1 s, recency 500 ms (the default), and a
/// Cmd-Left remap.
fn cfg(extra: &str) -> std::sync::Arc<cabbie_config::Config> {
    let settings = format!("[timeouts]\nsuspend_ms = 1000\n{extra}");
    config(&[
        ("settings.toml", &settings),
        (
            "keymaps/t.toml",
            &keymap("t", "{}", "\"Cmd-Left\" = \"Home\""),
        ),
    ])
}

#[test]
fn cmd_click_with_motion_before_the_click_arrives_as_ctrl_click() {
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX).down(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty(), "suspended");
    rig.motion(); // motion, then the click lands
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    assert_eq!(rig.down_now(), ["LEFTCTRL"], "Ctrl is down for the click");
    assert_eq!(rig.engine.next_deadline(), None, "resumed, so no timeout");
    rig.motion().pointer();
    assert!(rig.take_ev().is_empty(), "more activity changes nothing");
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"], "no extra lone tap");
    rig.assert_nothing_down();
}

#[test]
fn cmd_click_with_activity_inside_the_recency_window_arrives_as_ctrl_click() {
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX)
        .motion()
        .advance(499)
        .down(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"], "emitted at once");
    assert_eq!(rig.down_now(), ["LEFTCTRL"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
}

#[test]
fn outside_the_recency_window_the_modifier_is_suspended() {
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX)
        .pointer()
        .advance(500)
        .down(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty(), "500 ms is outside the window");
}

#[test]
fn the_recency_window_is_per_app_and_zero_turns_it_off() {
    let over = "[[timeouts.override]]\nwhen = { app = \"firefox\" }\npointer_recency_ms = 0\n";
    let mut rig = Rig::new(&cfg(over));
    rig.focus(FIREFOX).pointer().down(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty(), "no window in firefox");
    rig.up(KBD, "LEFTMETA").take_ev();
    rig.focus("org.gnome.Calculator")
        .pointer()
        .advance(300)
        .down(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
}

#[test]
fn a_recent_pointer_still_lets_a_remap_lift_the_modifier() {
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX)
        .pointer()
        .down(KBD, "LEFTMETA")
        .tap("LEFT");
    assert_eq!(
        rig.take_ev(),
        ["+LEFTCTRL", "-LEFTCTRL*", "+HOME*", "-HOME*"]
    );
    rig.up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty(), "lifted, so nothing to release");
}

#[test]
fn pointer_activity_brings_lifted_modifiers_back_to_rest() {
    // Cmd held, a remap used it (Ctrl never went down), then a click: Ctrl
    // must be down for the click.
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX).down(KBD, "LEFTMETA").tap("LEFT");
    assert_eq!(rig.take_ev(), ["+HOME*", "-HOME*"]);
    rig.pointer();
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
    rig.assert_nothing_down();
}

#[test]
fn pointer_activity_resumes_every_held_role() {
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX)
        .down(KBD, "LEFTMETA")
        .down(KBD, "LEFTSHIFT")
        .pointer();
    assert_eq!(rig.take_ev(), ["+LEFTCTRL", "+LEFTSHIFT"]);
    rig.up(KBD, "LEFTSHIFT").up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTSHIFT", "-LEFTCTRL"]);
}

#[test]
fn pointer_activity_with_nothing_held_emits_nothing() {
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX).pointer();
    assert!(rig.take_ev().is_empty());
    rig.down(KBD, "A").pointer();
    assert_eq!(rig.take_ev(), ["+A"], "a held key is left alone");
}

#[test]
fn with_screen_focus_off_pointer_activity_only_records_the_time() {
    let mut rig = Rig::new(&cfg(""));
    rig.focus(FIREFOX);
    rig.engine.set_screen_focus(false, &mut rig.out);
    rig.down(KBD, "LEFTMETA").take_ev();
    rig.pointer();
    assert!(rig.take_ev().is_empty());
    assert_eq!(rig.down_now(), ["LEFTMETA"], "the raw key is untouched");
    rig.up(KBD, "LEFTMETA").take_ev();
    rig.engine.set_screen_focus(true, &mut rig.out);
    rig.down(KBD, "LEFTMETA");
    assert_eq!(
        rig.take_ev(),
        ["+LEFTCTRL"],
        "the recorded time still counts"
    );
}

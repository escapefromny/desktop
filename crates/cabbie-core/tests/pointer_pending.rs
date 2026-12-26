//! Pointer awareness for tap-and-hold keys (keys.md, Pointer awareness):
//! "Cmd-click has to arrive as Ctrl-click", so a pointer button press (or
//! the wheel) while a multipurpose key whose hold is a modifier is still
//! undecided resolves it as its hold, as another key going down does. The
//! modifier is then down when the click lands, and releasing the key types
//! no tap. Motion alone does not decide the key (R-R2-A-1): a tap made
//! while the mouse moves is still a tap. `Rig::pointer` is a button press,
//! `Rig::motion` is motion.

mod common;

use common::*;

const FIREFOX: &str = "firefox";

/// CapsLock taps Esc and holds as `hold`; every role suspended for 1 s.
fn caps(hold: &str) -> Rig {
    let mp = format!(
        "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = {{ tap = \"ESC\", hold = {hold} }}\n"
    );
    let cfg = config(&[
        ("settings.toml", "[timeouts]\nsuspend_ms = 1000\n"),
        ("modmaps/m.toml", &mp),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(FIREFOX);
    rig
}

#[test]
fn pointer_activity_resolves_a_held_cmd_hold_so_the_click_is_a_ctrl_click() {
    let mut rig = caps("\"Cmd\"");
    rig.down(KBD, "CAPSLOCK");
    assert!(rig.take_ev().is_empty(), "undecided");
    rig.pointer();
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    assert_eq!(rig.down_now(), ["LEFTCTRL"], "Ctrl is down for the click");
    assert_eq!(rig.engine.next_deadline(), None, "resolved and resumed");
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"], "no Esc tap");
    rig.assert_nothing_down();
}

#[test]
fn pointer_activity_resolves_a_raw_hold() {
    let mut rig = caps("{ raw = \"LEFTCTRL\" }");
    rig.down(KBD, "CAPSLOCK").pointer();
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"], "no Esc tap");
    rig.assert_nothing_down();
}

#[test]
fn pointer_activity_resolves_a_modifier_key_hold() {
    let mut rig = caps("\"LEFTSHIFT\"");
    rig.down(KBD, "CAPSLOCK").pointer();
    assert_eq!(rig.take_ev(), ["+LEFTSHIFT"]);
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTSHIFT"]);
    rig.assert_nothing_down();
}

#[test]
fn pointer_activity_leaves_a_non_modifier_hold_undecided() {
    let mut rig = caps("\"F5\"");
    rig.down(KBD, "CAPSLOCK").pointer();
    assert!(
        rig.take_ev().is_empty(),
        "F5 is not a modifier for the click"
    );
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take(), ["ESC"], "still a tap");
    rig.assert_nothing_down();
}

#[test]
fn pointer_activity_resolves_the_hold_next_to_a_held_role() {
    let mut rig = caps("\"Cmd\"");
    rig.down(KBD, "LEFTSHIFT").down(KBD, "CAPSLOCK").pointer();
    assert_eq!(rig.take_ev(), ["+LEFTCTRL", "+LEFTSHIFT"]);
    rig.up(KBD, "CAPSLOCK").up(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL", "-LEFTSHIFT"]);
    rig.assert_nothing_down();
}

#[test]
fn with_screen_focus_off_pointer_activity_resolves_nothing() {
    let mut rig = caps("\"Cmd\"");
    rig.down(KBD, "CAPSLOCK");
    rig.engine.set_screen_focus(false, &mut rig.out);
    rig.pointer();
    assert!(rig.take_ev().is_empty());
}

#[test]
fn a_tap_pressed_inside_the_recency_window_is_still_a_tap() {
    // The recency window rescues a modifier: a key still deciding between
    // a tap and a hold is not one yet, and resolving it as its hold would
    // swallow every Esc typed within 500 ms of using the mouse.
    let mut rig = caps("\"Cmd\"");
    rig.pointer().advance(100).down(KBD, "CAPSLOCK");
    assert!(rig.take_ev().is_empty(), "undecided");
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take(), ["ESC"]);
    rig.assert_nothing_down();
}

#[test]
fn pointer_activity_after_a_press_inside_the_recency_window_resolves_it() {
    // Pressed inside the recency window, then more pointer activity (the
    // motion or button press of the click): that resolves the hold.
    let mut rig = caps("\"Cmd\"");
    rig.pointer().advance(100).down(KBD, "CAPSLOCK").pointer();
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
}

/// CapsLock with `hold`, suspend `suspend_ms`, tapped for 80 ms while the
/// pointer moves every 5 ms, starting 5 ms before the press.
fn tap_under_motion(hold: &str, suspend_ms: u32) -> Rig {
    let mp = format!(
        "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = {{ tap = \"ESC\", hold = {hold} }}\n"
    );
    let settings = format!("[timeouts]\nsuspend_ms = {suspend_ms}\n");
    let cfg = config(&[("settings.toml", &settings), ("modmaps/m.toml", &mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(FIREFOX);
    rig.motion().advance(5).down(KBD, "CAPSLOCK");
    for _ in 0..16 {
        rig.advance(5).motion();
    }
    rig.up(KBD, "CAPSLOCK");
    rig
}

#[test]
fn a_tap_under_continuous_motion_still_types_its_tap() {
    // R-R2-A-1: motion does not decide a tap-and-hold key; only a button
    // press or the wheel does. Dismissing a menu with Esc while the mouse
    // moves works.
    for suspend in [1000, 0] {
        for hold in ["\"Cmd\"", "{ raw = \"RIGHTCTRL\" }", "\"LEFTMETA\""] {
            let mut rig = tap_under_motion(hold, suspend);
            assert_eq!(rig.take(), ["ESC"], "hold {hold}, suspend {suspend}");
            rig.assert_nothing_down();
        }
    }
}

#[test]
fn motion_leaves_the_key_undecided_and_a_click_then_resolves_it() {
    let mut rig = caps("\"Cmd\"");
    rig.down(KBD, "CAPSLOCK").motion().advance(5).motion();
    assert!(rig.take_ev().is_empty(), "still undecided");
    assert!(
        rig.engine.next_deadline().is_some(),
        "the timeout still runs"
    );
    rig.pointer();
    assert_eq!(
        rig.take_ev(),
        ["+LEFTCTRL"],
        "Ctrl is down before the click"
    );
    rig.motion().up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"], "no Esc tap");
    rig.assert_nothing_down();
}

#[test]
fn motion_then_the_timeout_resolves_the_hold() {
    let mut rig = caps("\"Cmd\"");
    rig.down(KBD, "CAPSLOCK").motion();
    rig.wait(1000).motion();
    assert_eq!(rig.down_now(), ["LEFTCTRL"], "held past its timeout");
    rig.up(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.assert_nothing_down();
}

#[test]
fn motion_still_resumes_a_held_role_next_to_an_undecided_key() {
    let mut rig = caps("\"Cmd\"");
    rig.down(KBD, "LEFTMETA").down(KBD, "CAPSLOCK");
    assert!(rig.take_ev().is_empty());
    rig.motion();
    assert_eq!(
        rig.take_ev(),
        ["+LEFTCTRL"],
        "Cmd resumed; CapsLock undecided"
    );
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["+ESC", "-ESC"], "the tap");
    assert_eq!(rig.down_now(), ["LEFTCTRL"], "with the resumed Cmd down");
    rig.up(KBD, "LEFTMETA");
    rig.take_ev();
    rig.assert_nothing_down();
}

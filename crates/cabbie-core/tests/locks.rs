//! Num Lock and Caps Lock state as `when` tests it (keys.md, Keymaps and
//! modmaps: `numlock`, `capslock` are LED state). The daemon may not know
//! a lock: an Apple keyboard has no Num Lock LED, and a keyboard without
//! LEDs says nothing about either. While a lock is unknown, a `when` part
//! that names it holds for neither value, so a keypad key goes out as it
//! is and the desktop, which knows its own lock state, decides what it
//! does (R-R1-B-6).

mod common;

use common::*;

const APP: &str = "org.gnome.Calculator";

/// KP1 is END with Num Lock off, F1 with it on; Esc is F2 with Caps Lock
/// on, F3 with it off.
fn rig() -> Rig {
    let cfg = config(&[
        (
            "modmaps/a.toml",
            &format!(
                "{}{}",
                modmap("off", "{ numlock = false }", "KP1 = \"END\""),
                modmap("on", "{ numlock = true }", "KP1 = \"F1\"")
            ),
        ),
        (
            "modmaps/b.toml",
            &format!(
                "{}{}",
                modmap("caps", "{ capslock = true }", "ESC = \"F2\""),
                modmap("nocaps", "{ capslock = false }", "ESC = \"F3\"")
            ),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig
}

fn modmap(name: &str, when: &str, map: &str) -> String {
    format!("[[modmap]]\nname = \"{name}\"\nwhen = {when}\n[modmap.map]\n{map}\n")
}

fn tap(rig: &mut Rig, key: &str) -> Vec<String> {
    rig.tap(key);
    rig.take()
}

#[test]
fn the_engine_starts_with_both_locks_unknown() {
    let mut rig = rig();
    assert_eq!(rig.engine.locks(), (None, None));
    assert_eq!(tap(&mut rig, "KP1"), ["KP1"], "neither Num Lock rule holds");
    assert_eq!(
        tap(&mut rig, "ESC"),
        ["ESC"],
        "neither Caps Lock rule holds"
    );
}

#[test]
fn a_known_lock_selects_its_rule_and_the_unknown_one_still_none() {
    let mut rig = rig();
    rig.engine.set_lock_state(None, Some(true));
    assert_eq!(rig.engine.locks(), (None, Some(true)));
    assert_eq!(tap(&mut rig, "KP1"), ["KP1"]);
    assert_eq!(tap(&mut rig, "ESC"), ["F2"]);
    rig.engine.set_lock_state(Some(false), Some(false));
    assert_eq!(tap(&mut rig, "KP1"), ["END"]);
    assert_eq!(tap(&mut rig, "ESC"), ["F3"]);
    rig.engine.set_lock_state(Some(true), None);
    assert_eq!(tap(&mut rig, "KP1"), ["F1"]);
    assert_eq!(tap(&mut rig, "ESC"), ["ESC"]);
    // Back to unknown.
    rig.engine.set_lock_state(None, None);
    assert_eq!(tap(&mut rig, "KP1"), ["KP1"]);
}

#[test]
fn set_locks_sets_both_as_known() {
    let mut rig = rig();
    rig.engine.set_locks(true, false);
    assert_eq!(rig.engine.locks(), (Some(true), Some(false)));
    assert_eq!(tap(&mut rig, "KP1"), ["F1"]);
    assert_eq!(tap(&mut rig, "ESC"), ["F3"]);
}

#[test]
fn a_timeout_override_on_an_unknown_lock_does_not_apply() {
    let settings = "[timeouts]\nmultipurpose_ms = 1000\n[[timeouts.override]]\nwhen = { numlock = false }\nmultipurpose_ms = 200\n";
    let mp = "[[multipurpose]]\nname = \"f9\"\n[multipurpose.map]\nF9 = { tap = \"F9\", hold = \"F10\" }\n";
    let cfg = config(&[("settings.toml", settings), ("modmaps/m.toml", mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    let timeout = |rig: &mut Rig| {
        rig.down(KBD, "F9");
        let at = rig.engine.next_deadline().unwrap();
        rig.up(KBD, "F9");
        assert_eq!(rig.take(), ["F9"]);
        at - rig.engine.now()
    };
    let ms = std::time::Duration::from_millis;
    assert_eq!(timeout(&mut rig), ms(1000), "unknown");
    rig.engine.set_lock_state(Some(false), None);
    assert_eq!(timeout(&mut rig), ms(200), "known off");
    rig.engine.set_lock_state(Some(true), None);
    assert_eq!(timeout(&mut rig), ms(1000), "known on");
}

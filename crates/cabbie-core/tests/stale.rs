//! Keys decided after a change (keys.md, Lifecycle: "A valid change
//! applies from the next key press"; Constraints: context matching "is
//! evaluated once per focus change"). A tap-and-hold key released or timed
//! out, or a repeating key evaluated again on a modifier change, after a
//! reload, focus, feature or setting change is looked up with the keymaps
//! and timeout overrides that apply after the change, never with the lists
//! built for the config or context before it (R-X-A-1, R-X-A-2).

mod common;

use std::sync::Arc;
use std::time::Duration;

use cabbie_config::{Config, Feature, Setting, SettingValue};
use common::*;

const APP: &str = "org.gnome.Calculator";

/// F9 taps Esc and holds F7 (a key hold), 1 s by default.
const MP: &str =
    "[[multipurpose]]\nname = \"mp\"\n[multipurpose.map]\nF9 = { tap = \"ESC\", hold = \"F7\" }\n";

/// Three keymaps that all apply, and two modmaps; what F9 decides is in
/// the last keymap, so a list built for this config holds index 2.
fn three() -> Arc<Config> {
    config_suspended(&[
        (
            "modmaps/1.toml",
            "[[modmap]]\nname = \"x\"\n[modmap.map]\nF11 = \"F12\"\n",
        ),
        ("modmaps/2.toml", MP),
        ("keymaps/1.toml", &keymap("a", "{}", "\"Cmd-Z\" = \"F1\"")),
        ("keymaps/2.toml", &keymap("b", "{}", "\"Cmd-Y\" = \"F2\"")),
        (
            "keymaps/3.toml",
            &keymap(
                "c",
                "{}",
                "ESC = \"F6\"\nF7 = \"F8\"\n\"Shift-Cmd-J\" = \"Ctrl-Shift-Right\"\n\"Cmd-J\" = \"Ctrl-Right\"",
            ),
        ),
    ])
}

/// One keymap that maps none of what F9 or J decides, and one modmap.
fn one() -> Arc<Config> {
    config_suspended(&[
        ("modmaps/2.toml", MP),
        ("keymaps/1.toml", &keymap("a", "{}", "\"Cmd-Z\" = \"F1\"")),
    ])
}

fn rig(cfg: &Arc<Config>) -> Rig {
    let mut rig = Rig::new(cfg);
    rig.focus(APP);
    rig.tap("A").take_ev(); // the device's lists are built now
    rig
}

#[test]
fn reload_then_tap_of_pending_key() {
    let mut rig = rig(&three());
    rig.down(KBD, "F9");
    assert!(rig.take_ev().is_empty(), "undecided");
    rig.engine.set_config(one());
    rig.up(KBD, "F9");
    assert_eq!(rig.take_ev(), ["+ESC", "-ESC"], "the new config's keymaps");
    rig.assert_nothing_down();
}

#[test]
fn reload_then_timeout_of_pending_key_with_key_hold() {
    let mut rig = rig(&three());
    rig.down(KBD, "F9");
    rig.engine.set_config(one());
    rig.wait(1000);
    assert_eq!(rig.take_ev(), ["+F7"], "F7 through the defaults, not F8");
    rig.up(KBD, "F9");
    assert_eq!(rig.take_ev(), ["-F7"]);
    rig.assert_nothing_down();
}

#[test]
fn reload_then_modifier_release_under_repeating_chord() {
    let mut rig = rig(&three());
    rig.down(KBD, "LEFTSHIFT")
        .down(KBD, "LEFTMETA")
        .down(KBD, "J")
        .repeat(KBD, "J")
        .take_ev();
    assert_eq!(rig.down_now(), ["LEFTCTRL", "LEFTSHIFT", "RIGHT"]);
    rig.engine.set_config(one());
    rig.up(KBD, "LEFTSHIFT");
    // Cmd-J is no longer mapped: J goes out again through the defaults.
    assert_eq!(rig.down_now(), ["LEFTCTRL", "J"]);
    rig.up(KBD, "J").up(KBD, "LEFTMETA");
    rig.assert_nothing_down();
}

#[test]
fn reload_then_tap_of_pending_key_uses_the_new_keymap_at_the_old_index() {
    // Before: one keymap mapping Esc. After: keymap 0 does not apply here
    // and keymap 1 maps Esc. A list built before the reload holds index 0.
    let before = config(&[
        ("modmaps/2.toml", MP),
        ("keymaps/1.toml", &keymap("a", "{}", "ESC = \"F6\"")),
    ]);
    let after = config(&[
        ("modmaps/2.toml", MP),
        (
            "keymaps/1.toml",
            &keymap("o", "{ app = \"other\" }", "ESC = \"F3\""),
        ),
        ("keymaps/2.toml", &keymap("b", "{}", "ESC = \"F5\"")),
    ]);
    let mut rig = rig(&before);
    rig.down(KBD, "F9");
    rig.engine.set_config(after);
    rig.up(KBD, "F9");
    assert_eq!(rig.take(), ["F5"]);
}

#[test]
fn focus_change_then_tap_of_pending_key_uses_new_app() {
    let cfg = config(&[
        ("groups.toml", GROUPS),
        ("modmaps/2.toml", MP),
        (
            "keymaps/1.toml",
            &keymap("ff", "{ app = \"firefox\" }", "ESC = \"F5\""),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus("kitty").tap("A").take_ev();
    rig.down(KBD, "F9");
    rig.focus("firefox");
    rig.up(KBD, "F9");
    assert_eq!(rig.take(), ["F5"], "Firefox's keymap");
}

#[test]
fn focus_change_then_timeout_of_pending_key_uses_new_app() {
    let cfg = config(&[
        ("modmaps/2.toml", MP),
        (
            "keymaps/1.toml",
            &keymap("ff", "{ app = \"firefox\" }", "F7 = \"F5\""),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus("kitty").tap("A").take_ev();
    rig.down(KBD, "F9");
    rig.focus("firefox");
    rig.wait(1000);
    assert_eq!(rig.take_ev(), ["+F5*"], "Firefox's keymap maps the hold");
    rig.up(KBD, "F9");
    rig.assert_nothing_down();
}

/// F9 as above, with a 200 ms `multipurpose` override gated on `user_a`.
fn overridden() -> Rig {
    let settings =
        "[[timeouts.override]]\nwhen = { feature = \"user_a\" }\nmultipurpose_ms = 200\n";
    let cfg = config(&[("settings.toml", settings), ("modmaps/2.toml", MP)]);
    let mut rig = Rig::new(&cfg);
    rig.engine.set_feature(Feature::UserA, false);
    rig.focus(APP).tap("A").take_ev();
    rig
}

#[test]
fn feature_toggle_then_timeout_of_pending_key_uses_the_new_override() {
    let mut rig = overridden();
    rig.down(KBD, "F9");
    let since = rig.engine.now();
    assert_eq!(
        rig.engine.next_deadline(),
        Some(since + Duration::from_secs(1))
    );
    rig.engine.set_feature(Feature::UserA, true);
    assert_eq!(
        rig.engine.next_deadline(),
        Some(since + Duration::from_millis(200)),
        "the override applies once its feature is on"
    );
    rig.wait(200);
    assert_eq!(rig.take_ev(), ["+F7"], "resolved at the new timeout");
    rig.up(KBD, "F9");
    rig.assert_nothing_down();
}

#[test]
fn feature_toggle_off_then_timeout_of_pending_key_drops_the_override() {
    let mut rig = overridden();
    rig.engine.set_feature(Feature::UserA, true);
    rig.down(KBD, "F9");
    let since = rig.engine.now();
    assert_eq!(
        rig.engine.next_deadline(),
        Some(since + Duration::from_millis(200))
    );
    rig.engine.set_feature(Feature::UserA, false);
    rig.wait(200);
    assert!(rig.take_ev().is_empty(), "still undecided at 200 ms");
    assert_eq!(
        rig.engine.next_deadline(),
        Some(since + Duration::from_secs(1))
    );
    rig.wait(800);
    assert_eq!(rig.take_ev(), ["+F7"]);
}

#[test]
fn setting_change_then_tap_of_pending_key_uses_the_new_kbtype() {
    let cfg = config(&[
        ("modmaps/2.toml", MP),
        (
            "keymaps/1.toml",
            &keymap("ibm", "{ kbtype = \"ibm\" }", "ESC = \"F5\""),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).tap("A").take_ev(); // an Apple keyboard
    rig.down(KBD, "F9");
    rig.engine
        .set_setting(Setting::KbtypeOverride, SettingValue::Choice("ibm"))
        .unwrap();
    rig.up(KBD, "F9");
    assert_eq!(rig.take(), ["F5"], "the IBM keymap applies now");
}

#[test]
fn a_device_added_after_a_change_has_current_lists() {
    // A second keyboard added after the focus change, whose first key is
    // a pending one resolved by its timeout, uses the current keymaps.
    let cfg = config(&[
        ("modmaps/2.toml", MP),
        (
            "keymaps/1.toml",
            &keymap("ff", "{ app = \"firefox\" }", "F7 = \"F5\""),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus("firefox");
    rig.engine.add_device(
        KBD2,
        cabbie_core::DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Apple),
            keypad_excluded: false,
        },
    );
    rig.down(KBD2, "F9").wait(1000);
    assert_eq!(rig.take_ev(), ["+F5*"]);
    rig.up(KBD2, "F9");
    rig.assert_nothing_down();
}

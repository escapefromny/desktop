//! Every method of `com.escapefromny.cabbie1`, through the session to the
//! daemon and back out through `Status()` and `StatusChanged`.

use cabbie_config::{Context, Feature, KbType};
use zbus::zvariant::Value;

use super::*;

fn rig() -> Rig {
    Rig::start(Options {
        files: vec![
            groups(),
            keymap("term", "{ context = \"terminal\" }", "\"Cmd-K\" = \"F9\""),
            keymap("user a", "{ feature = \"user_a\" }", "\"Cmd-J\" = \"F8\""),
        ],
        devices: kbd(),
        ..Options::default()
    })
}

#[test]
fn set_focus_reaches_the_engine_and_status() {
    let mut rig = rig();
    assert!(
        !presses(&rig.cmd("K"), "F9"),
        "gui: the terminal keymap is off"
    );
    let n = rig.count(|rig| {
        rig.call("SetFocus", &("org.kitty", "kitty", "~")).unwrap();
    });
    assert_eq!(n, 1);
    let s = rig.status().engine;
    assert_eq!(
        (s.focus.app_id.as_str(), s.focus.wm_class.as_str()),
        ("org.kitty", "kitty")
    );
    assert_eq!(s.focus.title, "~");
    assert_eq!(s.context, Context::Terminal);
    assert_eq!(s.groups, ["terminals"]);
    assert_eq!(s.active_keymaps, ["term", "user a"]);
    assert!(presses(&rig.cmd("K"), "F9"));
}

#[test]
fn a_title_only_focus_change_updates_status_without_a_signal() {
    let mut rig = rig();
    rig.call("SetFocus", &("", "kitty", "one")).unwrap();
    rig.settle();
    let n = rig.count(|rig| {
        rig.call("SetFocus", &("", "kitty", "two")).unwrap();
        rig.call("SetFocus", &("", "kitty", "two")).unwrap();
    });
    assert_eq!(n, 0);
    assert_eq!(rig.status().engine.focus.title, "two");
}

#[test]
fn set_enabled_lets_go_of_the_keyboard_and_takes_it_back() {
    let mut rig = rig();
    assert!(rig.status().engine.devices[0].grabbed);
    let n = rig.count(|rig| {
        rig.call("SetEnabled", &(false,)).unwrap();
    });
    assert_eq!(n, 1);
    let s = rig.status().engine;
    assert!(!s.enabled);
    assert!(!s.devices[0].grabbed);
    assert!(rig.seen.open.lock().unwrap().is_empty());
    let n = rig.count(|rig| {
        rig.call("SetEnabled", &(false,)).unwrap();
    });
    assert_eq!(n, 0, "no change, no signal");
    let n = rig.count(|rig| {
        rig.call("SetEnabled", &(true,)).unwrap();
    });
    assert_eq!(n, 1);
    assert!(rig.status().engine.devices[0].grabbed);
    assert_eq!(rig.runtime_toml(), None, "enabled is not persisted");
}

#[test]
fn set_feature_applies_persists_and_signals_once() {
    let mut rig = rig();
    assert!(presses(&rig.cmd("J"), "F8"));
    let n = rig.count(|rig| {
        rig.call("SetFeature", &("user_a", false)).unwrap();
    });
    assert_eq!(n, 1);
    assert!(!rig.status().engine.features.contains(Feature::UserA));
    assert!(!presses(&rig.cmd("J"), "F8"));
    let saved = rig.runtime_toml().unwrap();
    assert!(saved.contains("[features]\nuser_a = false\n"), "{saved}");
    assert!(
        !rig.status()
            .engine
            .active_keymaps
            .contains(&"user a".into())
    );
    let n = rig.count(|rig| {
        rig.call("SetFeature", &("user_a", false)).unwrap();
    });
    assert_eq!(n, 0);
}

#[test]
fn set_setting_takes_enums_and_bools_and_persists_them() {
    let mut rig = rig();
    let n = rig.count(|rig| {
        rig.call("SetSetting", &("capslock_mode", Value::from("esc_and_cmd")))
            .unwrap();
        rig.call("SetSetting", &("multi_lang", Value::from(true)))
            .unwrap();
    });
    assert_eq!(n, 2);
    let s = rig.status().engine.settings;
    assert_eq!(s.capslock_mode.name(), "esc_and_cmd");
    assert!(s.multi_lang);
    let saved = rig.runtime_toml().unwrap();
    assert!(saved.contains("capslock_mode = \"esc_and_cmd\""), "{saved}");
    assert!(saved.contains("multi_lang = true"), "{saved}");
}

#[test]
fn kbtype_override_retypes_the_keyboards_in_status() {
    let mut rig = rig();
    assert_eq!(rig.status().engine.devices[0].kbtype, Some(KbType::Apple));
    let n = rig.count(|rig| {
        rig.call("SetSetting", &("kbtype_override", Value::from("ibm")))
            .unwrap();
    });
    assert_eq!(n, 1);
    assert_eq!(rig.status().engine.devices[0].kbtype, Some(KbType::Ibm));
}

#[test]
fn set_screen_focus_off_passes_keys_through_and_on_remaps_again() {
    let mut rig = rig();
    rig.call("SetFocus", &("", "kitty", "")).unwrap();
    let n = rig.count(|rig| {
        rig.call("SetScreenFocus", &(false,)).unwrap();
    });
    assert_eq!(n, 1);
    assert!(!rig.status().engine.screen_focus);
    let keys = rig.cmd("K");
    assert!(!presses(&keys, "F9"), "{keys:?}");
    assert!(
        presses(&keys, "LEFTMETA") && presses(&keys, "K"),
        "untouched"
    );
    let n = rig.count(|rig| {
        rig.call("SetScreenFocus", &(false,)).unwrap();
    });
    assert_eq!(n, 0);
    rig.call("SetScreenFocus", &(true,)).unwrap();
    assert!(rig.status().engine.screen_focus);
    assert!(presses(&rig.cmd("K"), "F9"));
}

#[test]
fn status_has_exactly_the_contracts_keys_and_types() {
    let rig = rig();
    let dict = rig.dict();
    let mut keys: Vec<(String, String)> = dict
        .iter()
        .map(|(k, v)| (k.clone(), v.value_signature().to_string()))
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            ("active_keymaps", "as"),
            ("config_error", "s"),
            ("context", "s"),
            ("desktop", "s"),
            ("desktop_version", "s"),
            ("devices", "aa{sv}"),
            ("distro", "s"),
            ("enabled", "b"),
            ("features", "a{sb}"),
            ("focus", "(sss)"),
            ("groups", "as"),
            ("keymap_generation", "t"),
            ("screen_focus", "b"),
            ("setting_choices", "a{sas}"),
            ("settings", "a{sv}"),
            ("version", "s"),
        ]
        .map(|(k, t)| (k.to_owned(), t.to_owned()))
    );
    let s = rig.status();
    assert_eq!(s.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(s.config_error, None);
    let d = &s.engine.devices[0];
    assert_eq!((d.name.as_str(), d.grabbed), ("test kbd", true));
    assert!(d.id.starts_with("b0003:v05ac:p0204:"), "{}", d.id);
}

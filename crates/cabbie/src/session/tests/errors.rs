//! The D-Bus error replies, and runtime.toml that cannot be read or
//! written: nothing applies, persists or signals for a refused call, and a
//! broken file never stops the daemon.

use cabbie_config::Feature;
use zbus::zvariant::Value;

use super::*;

fn rig() -> Rig {
    Rig::start(Options {
        devices: kbd(),
        ..Options::default()
    })
}

/// The D-Bus error name a call failed with.
fn error_name(e: zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(name, _, _) => name.to_string(),
        other => panic!("not a method error: {other:?}"),
    }
}

/// Runs a call that must fail, and checks it changed nothing.
fn refused(rig: &mut Rig, call: impl FnOnce(&Rig) -> zbus::Result<zbus::Message>) -> String {
    let before = rig.status();
    let mut result = None;
    let n = rig.count(|r| result = Some(call(r)));
    let name = error_name(result.unwrap().unwrap_err());
    assert_eq!(n, 0, "{name}: no signal");
    assert_eq!(rig.status(), before, "{name}: nothing changed");
    assert_eq!(rig.runtime_toml(), None, "{name}: nothing persisted");
    name
}

#[test]
fn an_unknown_feature_is_refused() {
    let mut rig = rig();
    let name = refused(&mut rig, |r| r.call("SetFeature", &("user_z", false)));
    assert_eq!(name, "com.escapefromny.cabbie1.Error.UnknownFeature");
}

#[test]
fn an_unknown_setting_is_refused() {
    let mut rig = rig();
    let name = refused(&mut rig, |r| {
        r.call("SetSetting", &("capslock", Value::from("caps")))
    });
    assert_eq!(name, "com.escapefromny.cabbie1.Error.UnknownSetting");
}

#[test]
fn a_value_of_the_wrong_type_or_not_allowed_is_invalid() {
    let mut rig = rig();
    let calls: [(&str, Value<'_>); 4] = [
        ("capslock_mode", Value::from(true)),
        ("capslock_mode", Value::from("nope")),
        ("multi_lang", Value::from("true")),
        ("kbtype_override", Value::from("mac")),
    ];
    for (setting, value) in calls {
        let name = refused(&mut rig, |r| r.call("SetSetting", &(setting, value)));
        assert_eq!(
            name, "com.escapefromny.cabbie1.Error.InvalidValue",
            "{setting}"
        );
    }
}

#[test]
fn runtime_toggles_from_the_file_apply_at_start() {
    let mut rig = Rig::start(Options {
        files: vec![keymap(
            "user a",
            "{ feature = \"user_a\" }",
            "\"Cmd-J\" = \"F8\"",
        )],
        devices: kbd(),
        runtime: Some("[features]\nuser_a = false\n[settings]\ncapslock_mode = \"cmd\"\n".into()),
        ..Options::default()
    });
    let s = rig.status().engine;
    assert!(!s.features.contains(Feature::UserA));
    assert_eq!(s.settings.capslock_mode.name(), "cmd");
    assert!(!presses(&rig.cmd("J"), "F8"), "the engine has it too");
    assert!(rig.logged().is_empty(), "{:?}", rig.logged());
}

#[test]
fn bad_entries_in_the_file_are_logged_once_and_the_rest_applies() {
    let rig = Rig::start(Options {
        runtime: Some("[features]\nnope = true\nuser_b = false\n".into()),
        ..Options::default()
    });
    assert!(!rig.status().engine.features.contains(Feature::UserB));
    let logged = rig.logged();
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(
        logged[0].contains("`features.nope`: unknown feature"),
        "{logged:?}"
    );
}

#[test]
fn an_unreadable_file_is_ignored_and_a_failed_save_still_applies() {
    let mut rig = Rig::start(Options {
        runtime_is_dir: true,
        ..Options::default()
    });
    let logged = rig.logged();
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(logged[0].contains("cannot read"), "{logged:?}");
    let n = rig.count(|rig| {
        rig.call("SetFeature", &("user_c", false)).unwrap();
    });
    assert_eq!(n, 1, "the call succeeds and applies");
    assert!(!rig.status().engine.features.contains(Feature::UserC));
    let logged = rig.logged();
    assert_eq!(logged.len(), 2, "{logged:?}");
    assert!(logged[1].contains("runtime.toml"), "{logged:?}");
}

#[test]
fn toggles_survive_a_restart() {
    let dir_text = {
        let mut rig = rig();
        rig.call("SetSetting", &("option_chars", Value::from("abc")))
            .unwrap();
        rig.settle();
        rig.runtime_toml().unwrap()
    };
    let rig = Rig::start(Options {
        runtime: Some(dir_text),
        ..Options::default()
    });
    assert_eq!(rig.status().engine.settings.option_chars.name(), "abc");
}

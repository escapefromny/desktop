//! What the daemon reads off the engine for `Status()` and diagnostics:
//! the last keyboard, the report for a chosen keyboard, and replacing
//! every toggle at once on a reload.

mod common;

use cabbie_config::{Feature, Features, KbType, Setting, SettingValue, Settings};
use cabbie_core::{DeviceId, DeviceInfo};
use common::*;

fn cfg() -> std::sync::Arc<cabbie_config::Config> {
    config(&[
        ("groups.toml", GROUPS),
        (
            "keymaps/10.toml",
            &keymap("apple only", "{ kbtype = \"apple\" }", "\"Cmd-K\" = \"F9\""),
        ),
        (
            "keymaps/20.toml",
            &keymap("ibm only", "{ kbtype = \"ibm\" }", "\"Cmd-K\" = \"F8\""),
        ),
        (
            "keymaps/30.toml",
            &keymap("user a", "{ feature = \"user_a\" }", "\"Cmd-J\" = \"F7\""),
        ),
    ])
}

fn with_ibm() -> Rig {
    let mut rig = Rig::new(&cfg());
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd ibm".into(),
            detected: Some(KbType::Ibm),
            keypad_excluded: false,
        },
    );
    rig
}

#[test]
fn last_device_follows_the_keys_and_forgets_a_removed_keyboard() {
    let mut rig = with_ibm();
    assert_eq!(rig.engine.last_device(), None);
    rig.tap("A");
    assert_eq!(rig.engine.last_device(), Some(KBD));
    rig.down(KBD2, "B").up(KBD2, "B");
    assert_eq!(rig.engine.last_device(), Some(KBD2));
    rig.engine.remove_device(KBD2, &mut rig.out);
    assert_eq!(rig.engine.last_device(), None);
}

#[test]
fn report_for_a_keyboard_lists_its_own_keymaps() {
    let mut rig = with_ibm();
    rig.focus("kitty");
    let apple = rig.engine.report_for(Some(KBD));
    assert_eq!(apple.device, "kbd one");
    assert_eq!(apple.kbtype, Some(KbType::Apple));
    assert_eq!(apple.keymaps, ["apple only", "user a"]);
    assert_eq!(apple.groups, ["terminals"]);
    let ibm = rig.engine.report_for(Some(KBD2));
    assert_eq!(ibm.device, "kbd ibm");
    assert_eq!(ibm.keymaps, ["ibm only", "user a"]);
    assert_eq!(ibm.wm_class, "kitty");
}

#[test]
fn report_for_no_or_an_unknown_keyboard_has_no_device_or_keymaps() {
    let mut rig = with_ibm();
    rig.focus("kitty");
    for device in [None, Some(DeviceId(99))] {
        let r = rig.engine.report_for(device);
        assert_eq!(r.device, "");
        assert_eq!(r.kbtype, None);
        assert!(r.keymaps.is_empty(), "{device:?}");
        assert_eq!(r.groups, ["terminals"], "groups do not need a device");
    }
}

#[test]
fn context_report_is_the_report_for_the_last_keyboard() {
    let mut rig = with_ibm();
    rig.down(KBD2, "B").up(KBD2, "B");
    assert_eq!(
        rig.engine.context_report(),
        rig.engine.report_for(Some(KBD2))
    );
}

#[test]
fn set_toggles_replaces_every_feature_and_setting() {
    let mut rig = with_ibm();
    let mut features = Features::defaults();
    features.set(Feature::UserA, false);
    let mut settings = Settings::default();
    settings
        .set(Setting::KbtypeOverride, SettingValue::Choice("ibm"))
        .unwrap();
    settings
        .set(Setting::ForcedNumpad, SettingValue::Bool(false))
        .unwrap();
    rig.engine.set_toggles(features, settings);
    assert_eq!(rig.engine.features(), features);
    assert_eq!(rig.engine.settings(), &settings);
    // The override retypes every keyboard, and the caches follow: the
    // apple keymap and the switched-off feature's keymap drop out.
    assert_eq!(rig.engine.device_kbtype(KBD), Some(KbType::Ibm));
    assert_eq!(rig.engine.report_for(Some(KBD)).keymaps, ["ibm only"]);
}

#[test]
fn set_toggles_back_to_the_defaults_restores_the_detected_types() {
    let mut rig = with_ibm();
    let mut settings = Settings::default();
    settings
        .set(Setting::KbtypeOverride, SettingValue::Choice("ibm"))
        .unwrap();
    rig.engine.set_toggles(Features::defaults(), settings);
    rig.engine
        .set_toggles(Features::defaults(), Settings::default());
    assert_eq!(rig.engine.device_kbtype(KBD), Some(KbType::Apple));
    assert_eq!(rig.engine.device_kbtype(KBD2), Some(KbType::Ibm));
}

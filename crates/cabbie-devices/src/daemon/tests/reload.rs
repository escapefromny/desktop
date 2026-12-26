//! Config reload and runtime settings: the device rules applied again to
//! every record, and keyboards retyped.

use std::sync::Arc;

use cabbie_config::{Features, KbType, Setting, SettingValue, Settings};

use super::*;
use crate::fixtures::*;
use crate::kbtype::Step as TypeStep;

fn rig() -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices: vec![
            ("event3", laptop_keyboard()),
            ("event4", magic_keyboard()),
            ("event5", mouse()),
            ("event20", rustdesk()),
        ],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

fn reload(rig: &mut Rig, toml: &str) {
    let config = Arc::new(config(toml));
    let r = Reload {
        features: config.features(),
        settings: *config.settings(),
        config,
    };
    rig.control(Control::Reload(Box::new(r)));
}

fn kbtype(rig: &Rig, event: &str) -> Option<KbType> {
    let r = rig.daemon.records().iter().find(|r| r.event == event)?;
    r.kbtype.as_ref().map(|(k, _)| *k)
}

#[test]
fn a_reload_hands_the_engine_the_config_and_toggles() {
    let mut rig = rig();
    let mut features = Features::defaults();
    features.set(cabbie_config::Feature::UserB, false);
    let config = Arc::new(config("[throttle]\npre_ms = 3\npost_ms = 4\n"));
    let settings = Settings::default();
    rig.control(Control::Reload(Box::new(Reload {
        config,
        features,
        settings,
    })));
    assert_eq!(rig.take(), [Op::Reload(features, settings)]);
    assert_eq!(rig.daemon.engine().throttle.pre(), Duration::from_millis(3));
}

#[test]
fn a_reload_that_changes_no_rule_leaves_every_device_open() {
    let mut rig = rig();
    reload(&mut rig, "[throttle]\npre_ms = 0\n");
    let ops = rig.take();
    assert!(
        !ops.iter()
            .any(|o| matches!(o, Op::Open(..) | Op::Close(_) | Op::Add(..))),
        "{ops:?}"
    );
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    assert_eq!(rig.state("event5"), Some(DeviceState::Watched));
}

#[test]
fn a_newly_excluded_keyboard_is_released_and_closed() {
    let mut rig = rig();
    let kb = rig.id("event4");
    rig.msg(k(kb, "A", 1));
    rig.take();
    reload(
        &mut rig,
        "[devices]\nexclude = [\"Apple Inc. Magic Keyboard\"]\n",
    );
    let ops = rig.take();
    let release = ops.iter().position(|o| *o == Op::Key(key("A").code(), 0));
    let close = ops.iter().position(|o| *o == Op::Close(kb));
    assert!(release.unwrap() < close.unwrap(), "{ops:?}");
    assert_eq!(rig.state("event4"), Some(DeviceState::Left));
    assert_eq!(kbtype(&rig, "event4"), None, "no longer a keyboard");
    // Keys from its stale reader do nothing.
    rig.msg(k(kb, "B", 1));
    assert!(!rig.take().iter().any(|o| matches!(o, Op::Key(..))));
    // The other keyboard is untouched.
    assert_eq!(rig.state("event3"), Some(DeviceState::Grabbed));
}

#[test]
fn a_newly_included_virtual_keyboard_is_grabbed_and_typed() {
    let mut rig = rig();
    assert_eq!(rig.state("event20"), Some(DeviceState::Left));
    reload(
        &mut rig,
        "[devices]\ninclude = [\"RustDesk UInput Keyboard\"]\n",
    );
    let id = rig.id("event20");
    let ops = rig.take();
    assert!(
        ops.contains(&Op::Open(
            "event20".into(),
            id,
            Kind::Keyboard {
                forward_pointer: false
            }
        )),
        "{ops:?}"
    );
    assert!(ops.iter().any(|o| matches!(o, Op::Add(i, _) if *i == id)));
    assert_eq!(rig.state("event20"), Some(DeviceState::Grabbed));
    assert!(kbtype(&rig, "event20").is_some());
    // And a reload without the rule lets it go again.
    reload(&mut rig, "");
    assert!(rig.take().contains(&Op::Close(id)));
    assert_eq!(rig.state("event20"), Some(DeviceState::Left));
}

#[test]
fn a_newly_included_keyboard_waits_while_disabled() {
    let mut rig = rig();
    rig.control(Control::SetEnabled(false));
    rig.take();
    reload(
        &mut rig,
        "[devices]\ninclude = [\"RustDesk UInput Keyboard\"]\n",
    );
    assert!(!rig.take().iter().any(|o| matches!(o, Op::Open(..))));
    assert_eq!(rig.state("event20"), Some(DeviceState::Disabled));
    rig.control(Control::SetEnabled(true));
    assert_eq!(rig.state("event20"), Some(DeviceState::Grabbed));
}

#[test]
fn a_new_device_override_retypes_a_grabbed_keyboard_without_reopening_it() {
    let mut rig = rig();
    let kb = rig.id("event4");
    reload(
        &mut rig,
        "[[devices.override]]\nname = \"Apple Inc. Magic Keyboard\"\nkbtype = \"ibm\"\n",
    );
    let ops = rig.take();
    assert!(!ops.iter().any(|o| matches!(o, Op::Open(..) | Op::Close(_))));
    let added: Vec<&Op> = ops.iter().filter(|o| matches!(o, Op::Add(..))).collect();
    assert_eq!(added.len(), 1, "{ops:?}");
    let Op::Add(id, info) = added[0] else {
        unreachable!()
    };
    assert_eq!((*id, info.detected), (kb, Some(KbType::Ibm)));
    let r = rig.daemon.records().iter().find(|r| r.event == "event4");
    let (kind, step) = r.unwrap().kbtype.clone().unwrap();
    assert_eq!(kind, KbType::Ibm);
    assert!(matches!(step, TypeStep::Override(_)), "{step:?}");
}

#[test]
fn a_new_keypad_exclusion_reaches_the_engine() {
    let mut rig = rig();
    reload(
        &mut rig,
        "[devices]\nkeypad_exclude = [\"AT Translated Set 2 keyboard\"]\n",
    );
    let ops = rig.take();
    let excluded: Vec<(DeviceId, bool)> = ops
        .iter()
        .filter_map(|o| match o {
            Op::Add(id, info) => Some((*id, info.keypad_excluded)),
            _ => None,
        })
        .collect();
    assert_eq!(excluded, [(rig.id("event3"), true)]);
}

#[test]
fn a_runtime_kbtype_override_retypes_every_keyboard_record() {
    let mut rig = rig();
    let choice = SettingValue::Choice("chromebook");
    rig.control(Control::Setting(Setting::KbtypeOverride, choice));
    assert_eq!(rig.take(), [Op::Setting(Setting::KbtypeOverride, choice)]);
    assert_eq!(kbtype(&rig, "event3"), Some(KbType::Chromebook));
    assert_eq!(kbtype(&rig, "event4"), Some(KbType::Chromebook));
    assert_eq!(kbtype(&rig, "event5"), None, "a pointer has no type");
    // pc_layout reaches the laptop keyboard once the override is gone.
    rig.control(Control::Setting(
        Setting::KbtypeOverride,
        SettingValue::Choice("auto"),
    ));
    rig.control(Control::Setting(
        Setting::PcLayout,
        SettingValue::Choice("position"),
    ));
    assert_eq!(kbtype(&rig, "event3"), Some(KbType::Windows));
    assert_eq!(kbtype(&rig, "event4"), Some(KbType::Apple));
}

#[test]
fn a_setting_the_engine_refuses_changes_nothing() {
    let mut rig = rig();
    let before = kbtype(&rig, "event3");
    rig.control(Control::Setting(
        Setting::PcLayout,
        SettingValue::Bool(true),
    ));
    assert_eq!(rig.take(), []);
    assert_eq!(kbtype(&rig, "event3"), before);
    assert_eq!(rig.daemon.settings, Settings::default());
}

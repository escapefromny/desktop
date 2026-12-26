//! `Status()`'s `a{sv}` form: encoding, decoding and their round trip.

use std::collections::HashMap;

use cabbie_config::settings::{CapslockMode, PcLayout};
use cabbie_config::{Context, Feature, Focus, KbType};
use cabbie_dbus::status::Dict;
use cabbie_dbus::{DeviceClass, DeviceStatus, EngineStatus, Status};
use zbus::zvariant::{OwnedValue, Value};

fn owned(v: impl Into<Value<'static>>) -> OwnedValue {
    OwnedValue::try_from(v.into()).unwrap()
}

fn rich() -> Status {
    let mut engine = EngineStatus {
        enabled: false,
        screen_focus: false,
        context: Context::Remote,
        focus: Focus {
            app_id: "org.remmina.Remmina".into(),
            wm_class: "remmina".into(),
            title: "work — RDP".into(),
        },
        groups: vec!["remotes".into(), "gtk".into()],
        active_keymaps: vec!["remote".into(), "globals".into()],
        devices: vec![
            DeviceStatus {
                name: "cabbie-test apple".into(),
                class: DeviceClass::Keyboard,
                kbtype: Some(KbType::Apple),
                grabbed: true,
                id: "usb-05ac:024f".into(),
            },
            DeviceStatus {
                name: "cabbie-test mouse".into(),
                class: DeviceClass::Pointer,
                kbtype: None,
                grabbed: false,
                id: "usb-046d:c52b".into(),
            },
        ],
        desktop: "gnome".into(),
        distro: "ubuntu".into(),
        desktop_version: Some(49),
        keymap_generation: 7,
        ..EngineStatus::default()
    };
    engine.features.set(Feature::EnterToRename, false);
    engine.features.set(Feature::UserF, false);
    engine.settings.capslock_mode = CapslockMode::LctrlRoleSwap;
    engine.settings.pc_layout = PcLayout::Position;
    engine.settings.enter_is_cmd = true;
    Status::new(engine, Some("a.toml:1:2: bad".into()))
}

#[test]
fn round_trip() {
    for status in [rich(), Status::new(EngineStatus::default(), None)] {
        assert_eq!(Status::from_dict(&status.to_dict()), Ok(status));
    }
}

#[test]
fn encoding_matches_the_contract() {
    let dict = rich().to_dict();
    assert_eq!(*dict["context"], Value::from("remote"));
    assert_eq!(*dict["config_error"], Value::from("a.toml:1:2: bad"));
    assert_eq!(*dict["enabled"], Value::from(false));
    let focus: (String, String, String) = dict["focus"].try_clone().unwrap().try_into().unwrap();
    assert_eq!(focus.1, "remmina");
    let settings: Dict = dict["settings"].try_clone().unwrap().try_into().unwrap();
    assert_eq!(*settings["capslock_mode"], Value::from("lctrl_role_swap"));
    assert_eq!(*settings["enter_is_cmd"], Value::from(true));
    let devices: Vec<Dict> = dict["devices"].try_clone().unwrap().try_into().unwrap();
    assert_eq!(*devices[0]["kbtype"], Value::from("apple"));
    assert_eq!(*devices[1]["kbtype"], Value::from(""), "not a keyboard");
    assert_eq!(*devices[1]["class"], Value::from("pointer"));
    let features: HashMap<String, bool> = dict["features"].try_clone().unwrap().try_into().unwrap();
    assert!(!features["enter_to_rename"] && features["macos_globals"]);
    assert_eq!(*dict["desktop"], Value::from("gnome"));
    assert_eq!(*dict["distro"], Value::from("ubuntu"));
    assert_eq!(*dict["desktop_version"], Value::from("49"));
    assert_eq!(*dict["keymap_generation"], Value::U64(7));
    assert_eq!(dict["keymap_generation"].value_signature(), "t");
}

#[test]
fn a_dict_without_keymap_generation_decodes_as_zero() {
    let mut dict = rich().to_dict();
    dict.remove("keymap_generation");
    let mut expected = rich();
    expected.engine.keymap_generation = 0;
    assert_eq!(Status::from_dict(&dict), Ok(expected));
    // As a 0.1.1 daemon sends it: none of this version's keys.
    for key in ENVIRONMENT_KEYS {
        dict.remove(key);
    }
    let status = Status::from_dict(&dict).unwrap();
    assert_eq!(status.engine.keymap_generation, 0);
    assert_eq!(status.engine.desktop, "");
}

#[test]
fn keymap_generation_must_be_a_u64() {
    for value in [owned("7"), owned(7u32), owned(7i64), owned(true)] {
        let mut dict = rich().to_dict();
        dict.insert("keymap_generation".into(), value);
        let err = Status::from_dict(&dict).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Status() `keymap_generation` has the wrong type"
        );
    }
    let mut dict = rich().to_dict();
    dict.insert("keymap_generation".into(), owned(u64::MAX));
    assert_eq!(
        Status::from_dict(&dict).unwrap().engine.keymap_generation,
        u64::MAX
    );
}

#[test]
fn an_unknown_environment_is_sent_as_empty_strings() {
    let dict = Status::new(EngineStatus::default(), None).to_dict();
    for key in ["desktop", "distro", "desktop_version"] {
        assert_eq!(*dict[key], Value::from(""), "{key}");
    }
}

/// The keys this version added to the 0.1.1 contract.
const ENVIRONMENT_KEYS: [&str; 3] = ["desktop", "distro", "desktop_version"];

#[test]
fn a_dict_from_an_older_daemon_decodes_with_an_unknown_environment() {
    let mut dict = rich().to_dict();
    for key in ENVIRONMENT_KEYS {
        dict.remove(key);
    }
    let mut expected = rich();
    expected.engine.desktop.clear();
    expected.engine.distro.clear();
    expected.engine.desktop_version = None;
    assert_eq!(Status::from_dict(&dict), Ok(expected));
    for key in ENVIRONMENT_KEYS {
        let mut dict = rich().to_dict();
        dict.remove(key);
        assert!(Status::from_dict(&dict).is_ok(), "{key} alone missing");
    }
}

#[test]
fn a_bad_desktop_version_or_environment_type_is_an_error() {
    let cases: Vec<(&str, OwnedValue, &str)> = vec![
        ("desktop", owned(true), "`desktop` has the wrong type"),
        ("distro", owned(1u32), "`distro` has the wrong type"),
        (
            "desktop_version",
            owned(49u32),
            "`desktop_version` has the wrong type",
        ),
        ("desktop_version", owned("forty"), "unknown value `forty`"),
        ("desktop_version", owned("-1"), "unknown value `-1`"),
    ];
    for (key, value, why) in cases {
        let mut dict = rich().to_dict();
        dict.insert(key.into(), value);
        let err = Status::from_dict(&dict).unwrap_err();
        assert!(err.to_string().contains(why), "{key}: {err}");
    }
}

#[test]
fn decoding_ignores_what_a_newer_daemon_may_add() {
    let mut dict = rich().to_dict();
    dict.insert("future_key".into(), owned(42u32));
    let mut features: HashMap<String, bool> =
        dict["features"].try_clone().unwrap().try_into().unwrap();
    features.insert("future_flag".into(), true);
    dict.insert("features".into(), owned(features));
    let mut settings: Dict = dict["settings"].try_clone().unwrap().try_into().unwrap();
    settings.insert("future_setting".into(), owned(7u32));
    dict.insert("settings".into(), owned(settings));
    assert_eq!(Status::from_dict(&dict), Ok(rich()));
}

#[test]
fn decoding_reports_a_missing_key() {
    for key in rich().to_dict().keys() {
        if key == "setting_choices"
            || key == "keymap_generation"
            || ENVIRONMENT_KEYS.contains(&key.as_str())
        {
            continue; // not decoded, or optional (older daemons)
        }
        let mut dict = rich().to_dict();
        dict.remove(key);
        let err = Status::from_dict(&dict).unwrap_err();
        assert!(
            err.to_string().contains(&format!("`{key}`")),
            "{key}: {err}"
        );
    }
}

#[test]
fn decoding_reports_wrong_types_and_unknown_values() {
    let cases: Vec<(&str, OwnedValue, &str)> = vec![
        ("enabled", owned("yes"), "wrong type"),
        ("focus", owned(("a", "b")), "wrong type"),
        ("focus", owned(("a", "b", "c", "d")), "wrong type"),
        ("focus", owned(("a", "b", true)), "wrong type"),
        ("focus", owned("a"), "wrong type"),
        ("groups", owned("terminals"), "wrong type"),
        ("context", owned("tty"), "unknown value `tty`"),
        ("version", owned(1u32), "wrong type"),
        ("config_error", owned(false), "wrong type"),
    ];
    for (key, value, why) in cases {
        let mut dict = rich().to_dict();
        dict.insert(key.into(), value);
        let err = Status::from_dict(&dict).unwrap_err();
        assert!(err.to_string().contains(why), "{key}: {err}");
    }
}

#[test]
fn decoding_checks_devices_and_settings() {
    let device = |class: &str, kbtype: &str| {
        let d = Dict::from([
            ("name".into(), owned("n")),
            ("class".into(), owned(class.to_owned())),
            ("kbtype".into(), owned(kbtype.to_owned())),
            ("grabbed".into(), owned(true)),
            ("id".into(), owned("i")),
        ]);
        owned(vec![d])
    };
    let mut dict = rich().to_dict();
    dict.insert("devices".into(), device("tablet", ""));
    assert!(
        Status::from_dict(&dict)
            .unwrap_err()
            .to_string()
            .contains("tablet")
    );
    dict.insert("devices".into(), device("keyboard", "mac"));
    assert!(
        Status::from_dict(&dict)
            .unwrap_err()
            .to_string()
            .contains("mac")
    );
    dict.insert("devices".into(), device("virtual", ""));
    assert_eq!(
        Status::from_dict(&dict).unwrap().engine.devices[0].class,
        DeviceClass::Virtual
    );
    let mut settings: Dict = dict["settings"].try_clone().unwrap().try_into().unwrap();
    settings.insert("capslock_mode".into(), owned("shouting"));
    dict.insert("settings".into(), owned(settings.clone()));
    assert!(
        Status::from_dict(&dict)
            .unwrap_err()
            .to_string()
            .contains("shouting")
    );
    settings.insert("capslock_mode".into(), owned(true));
    dict.insert("settings".into(), owned(settings.clone()));
    assert!(
        Status::from_dict(&dict)
            .unwrap_err()
            .to_string()
            .contains("capslock_mode")
    );
    settings.insert("capslock_mode".into(), owned(3u32));
    dict.insert("settings".into(), owned(settings));
    assert!(Status::from_dict(&dict).is_err());
}

#[test]
fn an_empty_config_error_decodes_as_none() {
    let mut dict = rich().to_dict();
    dict.insert("config_error".into(), owned(""));
    assert_eq!(Status::from_dict(&dict).unwrap().config_error, None);
}

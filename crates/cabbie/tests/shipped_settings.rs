//! The shipped `settings.toml` against keys.md, Features and settings, and
//! keys-defaults.md's divergences 1 (`pc_layout = "label"`) and 4
//! (`option_chars = "us"`). The inventory cases and the named tests set
//! the settings they need themselves, so without this a slip in the
//! shipped values would pass every other test.

mod support;

use std::time::Duration;

use cabbie_config::{
    DeviceMatch, DeviceOverride, Feature, KbType, Notifications, ScreenFocus, Setting, SettingValue,
};
use support::config;

use SettingValue::{Bool, Choice};

/// Every setting's default, from keys.md's Settings table.
const SETTINGS: [(Setting, SettingValue); 12] = [
    (Setting::CapslockMode, Choice("caps")),
    (Setting::OptionChars, Choice("us")),
    (Setting::ForcedNumpad, Bool(true)),
    (Setting::AltgrOnMenuKey, Bool(true)),
    (Setting::MediaArrowsFix, Bool(false)),
    (Setting::MultiLang, Bool(false)),
    (Setting::EnterIsCmd, Bool(false)),
    (Setting::LCmdTapIsSuper, Bool(false)),
    (Setting::LOptTapIsSuper, Bool(false)),
    (Setting::SublimeInVscode, Bool(false)),
    (Setting::KbtypeOverride, Choice("auto")),
    (Setting::PcLayout, Choice("label")),
];

#[test]
fn settings_shipped_defaults() {
    let cfg = config();
    for (setting, want) in SETTINGS {
        assert_eq!(cfg.settings().get(setting), want, "{setting}");
    }
}

#[test]
fn settings_table_covers_every_setting() {
    // A setting added to cabbie-config must get its spec default above.
    let names: Vec<_> = SETTINGS.iter().map(|(s, _)| s.name()).collect();
    let all: Vec<_> = Setting::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(names, all);
}

#[test]
fn settings_the_divergences_are_shipped() {
    // keys-defaults.md, Intentional divergences 1 and 4, named on their
    // own so a failure says which owner decision was undone.
    let s = config();
    assert_eq!(s.settings().get(Setting::PcLayout), Choice("label"));
    assert_eq!(s.settings().get(Setting::OptionChars), Choice("us"));
}

#[test]
fn settings_every_feature_is_on() {
    let features = config().features();
    assert_eq!(Feature::ALL.len(), 14);
    for &f in Feature::ALL {
        assert!(features.contains(f), "{f} is off");
    }
}

#[test]
fn settings_global_timeouts() {
    // keys.md: Modifier suspend (0), Actions (multipurpose 1 s) and
    // Pointer awareness (500 ms); the inventory's settings.md gives the
    // tap timings.
    let t = config().timeouts().global();
    assert_eq!(t.suspend, Duration::ZERO);
    assert_eq!(t.multipurpose, Duration::from_secs(1));
    assert_eq!(t.tap_interval, Duration::from_millis(250));
    assert_eq!(t.min_tap_delay, Duration::from_millis(70));
    assert_eq!(t.pointer_recency, Duration::from_millis(500));
}

#[test]
fn settings_screen_focus_watches() {
    assert_eq!(config().screen_focus(), ScreenFocus { watch: true });
}

#[test]
fn settings_every_notification_is_on() {
    assert_eq!(
        config().notifications(),
        Notifications {
            capslock: true,
            numlock: true,
            forced_numpad: true,
            config_errors: true,
        }
    );
}

#[test]
fn settings_devices() {
    // Inventory settings.md, Device selection: "Both the include and
    // exclude lists are empty, so every keyboard is grabbed", and keys.md,
    // Devices: a virtual device is grabbed only if an include rule names
    // it. settings.md, Keypad exclusion: `keypad_exclude` has no default
    // entry. keys-defaults.md, Device entries: the one `devices.override`
    // entry is the Keychron K3 as `apple`.
    let cfg = config();
    let devices = cfg.devices();
    let lists = [
        ("include", devices.include()),
        ("exclude", devices.exclude()),
        ("keypad_exclude", devices.keypad_exclude()),
    ];
    for (name, list) in lists {
        assert!(list.is_empty(), "devices.{name}: {list:?}");
    }
    assert_eq!(
        devices.overrides(),
        [DeviceOverride {
            device: DeviceMatch::Name("Keychron Keychron K3".into()),
            kbtype: KbType::Apple,
        }],
        "devices.override"
    );
}

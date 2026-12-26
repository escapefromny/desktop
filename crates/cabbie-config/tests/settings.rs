//! `settings.toml`: every section, its defaults, and its errors.

mod common;

use std::time::Duration;

use cabbie_config::{
    Config, Feature, Features, KbType, Launcher, Reset, Setting, SettingValue, Settings, StateKind,
    StateValue, TimeoutValues,
};
use common::*;

fn settings_errors(text: &str) -> Vec<String> {
    errors(&[("settings.toml", text)])
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn no_settings_file_means_every_default() {
    let cfg = Config::default();
    assert_eq!(cfg.features(), Features::defaults());
    assert_eq!(cfg.settings(), &Settings::default());
    assert_eq!(cfg.settings().capslock_mode.name(), "caps");
    assert_eq!(cfg.settings().option_chars.name(), "us");
    assert_eq!(cfg.settings().pc_layout.name(), "label");
    let t = cfg.timeouts().global();
    assert_eq!(t, TimeoutValues::default());
    assert_eq!(
        (
            t.suspend,
            t.multipurpose,
            t.tap_interval,
            t.min_tap_delay,
            t.pointer_recency
        ),
        (ms(0), ms(1000), ms(250), ms(70), ms(500))
    );
    assert!(cfg.timeouts().overrides().is_empty());
    assert_eq!(
        (cfg.throttle().pre(), cfg.throttle().post()),
        (ms(8), ms(12))
    );
    assert_eq!(cfg.launcher(), &Launcher::default());
    assert!(cfg.screen_focus().watch);
    assert!(cfg.devices().include().is_empty() && cfg.devices().overrides().is_empty());
    assert!(cfg.notifications().config_errors);
    assert!(cfg.states().is_empty());
    assert_eq!(cfg.groups().iter().count(), 0);
    let empty = load(&[("settings.toml", "")]);
    assert_eq!(empty.settings(), &Settings::default());
}

#[test]
fn features_and_settings() {
    let cfg = load(&[(
        "settings.toml",
        "[features]\ndialog_ergo = false\nuser_a = true\n[settings]\ncapslock_mode = \"esc_and_cmd\"\nmulti_lang = true\npc_layout = \"position\"\nkbtype_override = \"ibm\"\n",
    )]);
    let f = cfg.features();
    assert!(!f.contains(Feature::DialogErgo));
    assert_eq!(f.len(), Feature::ALL.len() - 1);
    let s = cfg.settings();
    assert_eq!(
        s.get(Setting::CapslockMode),
        SettingValue::Choice("esc_and_cmd")
    );
    assert!(s.multi_lang);
    assert_eq!(s.pc_layout.name(), "position");
    assert_eq!(s.kbtype_override.forced(), Some(KbType::Ibm));
    assert!(s.forced_numpad, "untouched settings keep defaults");
}

#[test]
fn feature_and_setting_errors() {
    assert_eq!(
        settings_errors(
            "[features]\nfinder = true\nuser_a = 1\n[settings]\npc_layout = \"pos\"\nmulti_lang = \"no\"\nnope = 1\n"
        ),
        [
            "settings.toml:2:1: unknown feature `finder`; expected one of: macos_globals, terminal_ergo, finder_mods, enter_to_rename, browser_shortcuts, vscode_shortcuts, dialog_ergo, level3_left_alt, user_a, user_b, user_c, user_d, user_e, user_f",
            "settings.toml:3:10: expected true or false, found an integer",
            "settings.toml:5:13: `pos` is not a value of `pc_layout`; expected one of: label, position",
            "settings.toml:6:14: expected true or false, found a string",
            "settings.toml:7:1: unknown setting `nope`; expected one of: capslock_mode, option_chars, forced_numpad, altgr_on_menu_key, media_arrows_fix, multi_lang, enter_is_cmd, l_cmd_tap_is_super, l_opt_tap_is_super, sublime_in_vscode, kbtype_override, pc_layout",
        ]
    );
}

#[test]
fn unknown_top_level_key() {
    assert_error(
        &[("settings.toml", "launcher = \"Ctrl-A\"\nfeature = 1\n")],
        "settings.toml:2:1: unknown key `feature` in settings.toml; expected launcher, features, settings, state, timeouts, throttle, screen_focus, devices, notifications",
    );
}

#[test]
fn state_declarations() {
    let cfg = load(&[(
        "settings.toml",
        "[state.enter_rename]\ndefault = true\nreset = \"app_change\"\n[state.deadkey]\ndefault = \"\"\nreset = \"next_key\"\n[state.mode]\ndefault = \"a\"\n",
    )]);
    let s = cfg.states();
    assert_eq!(s.len(), 3);
    let er = s.get(s.find("enter_rename").unwrap());
    assert_eq!(
        (er.kind(), er.reset()),
        (StateKind::Bool, Some(Reset::AppChange))
    );
    assert_eq!(er.default(), &StateValue::Bool(true));
    let dk = s.get(s.find("deadkey").unwrap());
    assert_eq!(
        (dk.kind(), dk.reset()),
        (StateKind::Str, Some(Reset::NextKey))
    );
    let mode = s.get(s.find("mode").unwrap());
    assert_eq!(mode.reset(), None);
    assert_eq!(mode.default(), &StateValue::Str("a".into()));
}

#[test]
fn state_type_is_optional_and_must_agree() {
    let cfg = load(&[(
        "settings.toml",
        "[state.a]\ntype = \"bool\"\ndefault = false\n[state.b]\ntype = \"string\"\ndefault = \"\"\n",
    )]);
    let s = cfg.states();
    assert_eq!(s.get(s.find("a").unwrap()).kind(), StateKind::Bool);
    assert_eq!(s.get(s.find("b").unwrap()).kind(), StateKind::Str);
    assert_eq!(
        settings_errors(
            "[state.a]\ntype = \"string\"\ndefault = true\n[state.b]\ntype = \"int\"\ndefault = 1\n[state.c]\ntype = \"bool\"\ndefault = 2\n"
        ),
        [
            "settings.toml:3:11: expected a string for a `string` variable, found a boolean",
            "settings.toml:5:8: unknown state type `int`; expected bool, string",
            "settings.toml:6:11: expected a boolean or a string, found an integer",
            "settings.toml:9:11: expected a boolean for a `bool` variable, found an integer",
        ]
    );
}

#[test]
fn state_declaration_errors() {
    assert_eq!(
        settings_errors(
            "[state.a]\nreset = \"app_change\"\n[state.b]\ndefault = 1\n[state.c]\ndefault = true\nreset = \"never\"\nextra = 2\n[state.\"d-e\"]\ndefault = true\n"
        ),
        [
            "settings.toml:1:1: [state.a] needs a `default`",
            "settings.toml:4:11: expected a boolean or a string, found an integer",
            "settings.toml:7:9: unknown reset `never`; expected one of: app_change, next_key",
            "settings.toml:8:1: unknown key `extra` in [state.c]; expected type, default, reset",
            "settings.toml:9:8: invalid state variable name `d-e`; use letters, digits and `_`",
        ]
    );
}

#[test]
fn settings_syntax_errors_are_reported_without_semantic_checks() {
    let found = settings_errors("[state.x\ndefault = true\nnope = 1\n");
    assert!(!found.is_empty());
    assert!(
        found.iter().all(|e| e.contains("invalid TOML")),
        "{found:?}"
    );
    assert!(found[0].starts_with("settings.toml:1:"), "{found:?}");
}

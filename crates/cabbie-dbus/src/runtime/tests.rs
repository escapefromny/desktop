use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use cabbie_config::settings::{CapslockMode, OptionChars};
use cabbie_config::{Feature, Features, Setting, SettingValue, Settings};

use super::{RuntimeState, runtime_path};

fn choice(setting: Setting, name: &str) -> SettingValue {
    setting.choice(name).unwrap()
}

#[test]
fn empty_state_changes_nothing() {
    let state = RuntimeState::default();
    assert!(state.is_empty());
    let (features, settings) = state.apply(Features::defaults(), &Settings::default());
    assert_eq!(features, Features::defaults());
    assert_eq!(settings, Settings::default());
    assert_eq!(state.feature(Feature::UserA), None);
    assert_eq!(state.setting(Setting::PcLayout), None);
}

#[test]
fn set_reports_whether_the_value_changed() {
    let mut state = RuntimeState::default();
    assert!(state.set_feature(Feature::DialogErgo, false));
    assert!(!state.set_feature(Feature::DialogErgo, false));
    assert!(state.set_feature(Feature::DialogErgo, true));
    // Setting a feature to the config's own value is still recorded.
    assert_eq!(state.feature(Feature::DialogErgo), Some(true));
    let cmd = choice(Setting::CapslockMode, "cmd");
    assert_eq!(state.set_setting(Setting::CapslockMode, cmd), Ok(true));
    assert_eq!(state.set_setting(Setting::CapslockMode, cmd), Ok(false));
    assert!(!state.is_empty());
}

#[test]
fn set_setting_refuses_invalid_values_and_changes_nothing() {
    let mut state = RuntimeState::default();
    let err = state
        .set_setting(Setting::ForcedNumpad, SettingValue::Choice("on"))
        .unwrap_err();
    assert_eq!(err.setting, Setting::ForcedNumpad);
    assert!(
        state
            .set_setting(Setting::OptionChars, SettingValue::Bool(true))
            .is_err()
    );
    assert!(
        state
            .set_setting(Setting::OptionChars, SettingValue::Choice("nope"))
            .is_err()
    );
    assert!(state.is_empty());
}

#[test]
fn apply_layers_runtime_values_over_the_config() {
    let mut config_features = Features::defaults();
    config_features.set(Feature::UserB, false);
    let config_settings = Settings {
        multi_lang: true,
        ..Settings::default()
    };
    let mut state = RuntimeState::default();
    state.set_feature(Feature::FinderMods, false);
    state.set_feature(Feature::UserB, true);
    state
        .set_setting(Setting::OptionChars, choice(Setting::OptionChars, "abc"))
        .unwrap();
    state
        .set_setting(Setting::ForcedNumpad, SettingValue::Bool(false))
        .unwrap();
    let (features, settings) = state.apply(config_features, &config_settings);
    assert!(!features.contains(Feature::FinderMods));
    assert!(features.contains(Feature::UserB));
    assert!(features.contains(Feature::MacosGlobals));
    assert_eq!(settings.option_chars, OptionChars::Abc);
    assert!(!settings.forced_numpad);
    // Untouched values follow the config.
    assert!(settings.multi_lang);
    assert_eq!(settings.capslock_mode, CapslockMode::Caps);
}

#[test]
fn every_feature_and_setting_round_trips_through_toml() {
    let mut state = RuntimeState::default();
    for (i, &f) in Feature::ALL.iter().enumerate() {
        state.set_feature(f, i % 2 == 0);
    }
    for &s in Setting::ALL {
        let value = match s.choices() {
            Some(choices) => SettingValue::Choice(choices[choices.len() - 1]),
            None => SettingValue::Bool(true),
        };
        state.set_setting(s, value).unwrap();
    }
    let text = state.to_toml();
    let (parsed, problems) = RuntimeState::parse(&text);
    assert!(problems.is_empty(), "{problems:?}\n{text}");
    assert_eq!(parsed, state);
}

#[test]
fn toml_text_is_stable_and_minimal() {
    let mut state = RuntimeState::default();
    assert!(
        !state.to_toml().contains('['),
        "empty state has no sections"
    );
    state.set_feature(Feature::UserF, false);
    state.set_feature(Feature::MacosGlobals, true);
    state
        .set_setting(
            Setting::KbtypeOverride,
            choice(Setting::KbtypeOverride, "ibm"),
        )
        .unwrap();
    let text = state.to_toml();
    let body: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(
        body,
        [
            "",
            "[features]",
            "macos_globals = true",
            "user_f = false",
            "",
            "[settings]",
            "kbtype_override = \"ibm\"",
        ]
    );
}

#[test]
fn parse_keeps_good_entries_and_lists_every_bad_one() {
    let text = r#"
        [features]
        dialog_ergo = false
        nope = true
        user_a = "off"

        [settings]
        capslock_mode = "cmd"
        option_chars = "klingon"
        forced_numpad = "yes"
        pc_layout = true
        mystery = 1

        [extra]
        x = 1
    "#;
    let (state, problems) = RuntimeState::parse(text);
    assert_eq!(state.feature(Feature::DialogErgo), Some(false));
    assert_eq!(state.feature(Feature::UserA), None);
    assert_eq!(
        state.setting(Setting::CapslockMode),
        Some(choice(Setting::CapslockMode, "cmd"))
    );
    assert_eq!(state.setting(Setting::OptionChars), None);
    assert_eq!(state.setting(Setting::ForcedNumpad), None);
    assert_eq!(
        problems,
        [
            "`features.nope`: unknown feature",
            "`features.user_a`: expected true or false",
            "`settings.option_chars`: `klingon` is not a value of `option_chars`",
            "`settings.forced_numpad`: expected true or false",
            "`settings.pc_layout`: expected a string",
            "`settings.mystery`: unknown setting",
            "`extra.x`: unknown section",
        ]
    );
}

#[test]
fn parse_rejects_a_section_that_is_not_a_table() {
    let (state, problems) = RuntimeState::parse("features = 3\n[settings]\nmulti_lang = true\n");
    assert_eq!(problems, ["`features`: expected a table"]);
    assert_eq!(
        state.setting(Setting::MultiLang),
        Some(SettingValue::Bool(true))
    );
}

#[test]
fn parse_is_case_sensitive() {
    let (state, problems) = RuntimeState::parse("[features]\nDialog_Ergo = false\n");
    assert!(state.is_empty());
    assert_eq!(problems, ["`features.Dialog_Ergo`: unknown feature"]);
}

#[test]
fn bad_toml_ignores_the_whole_file() {
    let (state, problems) = RuntimeState::parse("[features]\ndialog_ergo = false\n[[[\n");
    assert!(state.is_empty());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("invalid TOML: "), "{problems:?}");
    let (state, problems) = RuntimeState::parse("[features]\nuser_a = true\nuser_a = false\n");
    assert!(state.is_empty());
    assert_eq!(problems.len(), 1, "duplicate keys are a TOML error");
}

#[test]
fn empty_and_comment_only_files_are_empty_state() {
    for text in [
        "",
        "\n\n",
        "# nothing\n",
        &RuntimeState::default().to_toml(),
    ] {
        let (state, problems) = RuntimeState::parse(text);
        assert!(state.is_empty() && problems.is_empty(), "{text:?}");
    }
}

#[test]
fn runtime_path_prefers_an_absolute_xdg_state_home() {
    let home = Path::new("/home/u");
    assert_eq!(
        runtime_path(Some(OsStr::new("/var/state")), Some(home)),
        Some(PathBuf::from("/var/state/cabbie/runtime.toml"))
    );
    assert_eq!(
        runtime_path(None, Some(home)),
        Some(PathBuf::from("/home/u/.local/state/cabbie/runtime.toml"))
    );
}

#[test]
fn runtime_path_ignores_relative_or_empty_xdg_state_home() {
    let home = Path::new("/home/u");
    let fallback = Some(PathBuf::from("/home/u/.local/state/cabbie/runtime.toml"));
    assert_eq!(runtime_path(Some(OsStr::new("")), Some(home)), fallback);
    assert_eq!(
        runtime_path(Some(OsStr::new("rel/state")), Some(home)),
        fallback
    );
    assert_eq!(runtime_path(Some(OsStr::new("rel")), None), None);
    assert_eq!(runtime_path(None, None), None);
    assert_eq!(runtime_path(None, Some(Path::new(""))), None);
}

#[test]
fn the_header_says_how_to_get_back_to_the_config() {
    let mut state = RuntimeState::default();
    state.set_feature(Feature::UserA, false);
    state
        .set_setting(Setting::OptionChars, choice(Setting::OptionChars, "abc"))
        .unwrap();
    let text = state.to_toml();
    assert!(
        text.starts_with(
            "# Runtime toggles, written by cabbie. Values here override settings.toml\n\
             # in the config tree, which they never change. cabbie reads this file\n\
             # when it starts: to go back to the config's value, stop cabbie and\n\
             # delete the line (or this file).\n"
        ),
        "{text}"
    );
    // What it says holds: without the line, the config's value applies.
    let without: String = text
        .lines()
        .filter(|l| !l.starts_with("user_a"))
        .map(|l| format!("{l}\n"))
        .collect();
    let (parsed, problems) = RuntimeState::parse(&without);
    assert!(problems.is_empty(), "{problems:?}");
    let (features, settings) = parsed.apply(Features::defaults(), &Settings::default());
    assert!(
        features.contains(Feature::UserA),
        "back to the config's value"
    );
    assert_eq!(settings.option_chars, OptionChars::Abc);
}

use super::*;

#[test]
fn defaults_match_the_spec_table() {
    let s = Settings::default();
    let expected = [
        ("capslock_mode", "caps"),
        ("option_chars", "us"),
        ("forced_numpad", "true"),
        ("altgr_on_menu_key", "true"),
        ("media_arrows_fix", "false"),
        ("multi_lang", "false"),
        ("enter_is_cmd", "false"),
        ("l_cmd_tap_is_super", "false"),
        ("l_opt_tap_is_super", "false"),
        ("sublime_in_vscode", "false"),
        ("kbtype_override", "auto"),
        ("pc_layout", "label"),
    ];
    assert_eq!(Setting::ALL.len(), expected.len());
    for (name, value) in expected {
        let setting = Setting::from_name(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(s.get(setting).to_string(), value, "{name}");
    }
}

#[test]
fn choices_are_the_spec_values() {
    assert_eq!(
        Setting::CapslockMode.choices().unwrap(),
        [
            "caps",
            "caps_and_cmd",
            "cmd",
            "esc_and_cmd",
            "esc_and_lctrl",
            "esc_and_lctrl_role_swap",
            "lctrl_role_swap"
        ]
    );
    assert_eq!(
        Setting::OptionChars.choices().unwrap(),
        ["off", "us", "abc"]
    );
    assert_eq!(
        Setting::KbtypeOverride.choices().unwrap(),
        ["auto", "apple", "windows", "ibm", "chromebook"]
    );
    assert_eq!(Setting::PcLayout.choices().unwrap(), ["label", "position"]);
    let bools = Setting::ALL
        .iter()
        .filter(|s| s.choices().is_none())
        .count();
    assert_eq!(bools, 8);
}

#[test]
fn choice_lookup() {
    assert_eq!(
        Setting::PcLayout.choice("position"),
        Some(SettingValue::Choice("position"))
    );
    assert_eq!(Setting::PcLayout.choice("Position"), None);
    assert_eq!(Setting::MultiLang.choice("true"), None);
}

#[test]
fn set_then_get_every_setting() {
    for &setting in Setting::ALL {
        let values: Vec<SettingValue> = match setting.choices() {
            Some(choices) => choices.iter().map(|&c| SettingValue::Choice(c)).collect(),
            None => vec![SettingValue::Bool(true), SettingValue::Bool(false)],
        };
        for value in values {
            let mut s = Settings::default();
            s.set(setting, value).unwrap();
            assert_eq!(s.get(setting), value, "{setting}");
            for &other in Setting::ALL.iter().filter(|&&o| o != setting) {
                assert_eq!(
                    s.get(other),
                    Settings::default().get(other),
                    "{setting} touched {other}"
                );
            }
        }
    }
}

#[test]
fn set_rejects_wrong_kind_and_unknown_choice_without_change() {
    let mut s = Settings::default();
    let cases = [
        (Setting::CapslockMode, SettingValue::Bool(true)),
        (Setting::CapslockMode, SettingValue::Choice("hyper")),
        (Setting::MultiLang, SettingValue::Choice("true")),
        (Setting::PcLayout, SettingValue::Choice("caps")),
    ];
    for (setting, value) in cases {
        let e = s.set(setting, value).unwrap_err();
        assert_eq!(e, SettingError { setting, value });
        assert_eq!(s, Settings::default());
    }
    assert_eq!(
        s.set(Setting::OptionChars, SettingValue::Choice("x"))
            .unwrap_err()
            .to_string(),
        "`x` is not a value of `option_chars`; expected one of: off, us, abc"
    );
    assert_eq!(
        s.set(Setting::MultiLang, SettingValue::Choice("yes"))
            .unwrap_err()
            .to_string(),
        "`multi_lang` takes true or false, not `yes`"
    );
}

#[test]
fn kbtype_override_forced() {
    assert_eq!(KbtypeOverride::Auto.forced(), None);
    assert_eq!(KbtypeOverride::Ibm.forced(), Some(KbType::Ibm));
    for &o in &KbtypeOverride::ALL[1..] {
        assert_eq!(o.forced().unwrap().name(), o.name());
    }
}

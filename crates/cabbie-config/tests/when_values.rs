//! `when` keys beyond patterns: kbtype, context, desktop, feature, setting,
//! LEDs and state.
//! Each clause is the `when` of a timeout override at line 3, column 8.

mod common;

use cabbie_config::{Context, Feature, KbType, Setting, SettingValue, StateValue};
use common::*;

const GROUPS: &str = r#"
[app]
terminals = [".*ptyxis.*", "kitty"]
remotes = [{ app = "remmina", not_title = "Main" }]
[title]
compose = ["Write:.*", "Compose:.*"]
"#;

const STATES: &str = "[state.rename]\ndefault = true\n[state.dk]\ndefault = \"\"\n";

fn when(clause: &str) -> cabbie_config::Config {
    when_config(GROUPS, STATES, clause)
}

fn when_errors(clause: &str) -> Vec<String> {
    errors(&[
        ("groups.toml", GROUPS),
        ("settings.toml", &when_settings(STATES, clause)),
    ])
}

fn when_error(clause: &str, expected: &str) {
    assert_eq!(
        when_errors(clause),
        [format!("settings.toml:{expected}")],
        "{clause}"
    );
}

#[test]
fn kbtype_and_context() {
    let cfg = when(r#"{ kbtype = ["ibm", "chromebook"], context = "terminal" }"#);
    let c = condition(&cfg);
    let mut w = World::new();
    w.context = Context::Terminal;
    w.kbtype = KbType::Ibm;
    assert!(w.matches(c));
    w.kbtype = KbType::Apple;
    assert!(!w.matches(c));
    w.kbtype = KbType::Chromebook;
    w.context = Context::Gui;
    assert!(!w.matches(c));
    assert_eq!(c.kbtype().unwrap().len(), 2);
    when_error(
        r#"{ kbtype = ["apple", "mac"] }"#,
        "3:29: unknown kbtype `mac`; expected one of: apple, windows, ibm, chromebook",
    );
    when_error(
        r#"{ context = "GUI" }"#,
        "3:20: unknown context `GUI`; expected one of: gui, terminal, remote",
    );
    when_error(
        r#"{ context = [] }"#,
        "3:20: empty list for `context` matches nothing",
    );
    when_error(
        r#"{ kbtype = 1 }"#,
        "3:19: expected a string, found an integer",
    );
}

#[test]
fn desktop_distro_and_version() {
    let cfg =
        when(r#"{ desktop = ["kde", "GNOME"], distro = "Ubuntu", desktop_version = ">=40" }"#);
    let c = condition(&cfg);
    let mut w = World::new();
    w.desktop = "gnome".into();
    assert!(w.matches(c));
    w.desktop = "unity".into();
    assert!(!w.matches(c));
    w.desktop = "KDE".into();
    w.distro = "fedora".into();
    assert!(!w.matches(c));
    assert_eq!(c.desktop().unwrap(), ["kde", "gnome"]);
    assert_eq!(c.distro().unwrap(), ["ubuntu"]);

    // Dolphin before KDE Frameworks 6.
    let cfg = when(r#"{ desktop = "kde", desktop_version = "<6" }"#);
    let c = condition(&cfg);
    let mut w = World::new();
    w.desktop = "kde".into();
    for (version, expected) in [(Some(5), true), (Some(6), false), (None, false)] {
        w.desktop_version = version;
        assert_eq!(w.matches(c), expected, "{version:?}");
    }
    // A list is any-of; a comma inside one requirement is all-of.
    let cfg = when(r#"{ desktop_version = ["3", ">=40, <45"] }"#);
    let c = condition(&cfg);
    for (version, expected) in [
        (3, true),
        (4, false),
        (39, false),
        (40, true),
        (44, true),
        (45, false),
    ] {
        w.desktop_version = Some(version);
        assert_eq!(w.matches(c), expected, "{version}");
    }

    when_error(
        r#"{ desktop_version = ["5", "~6"] }"#,
        "3:34: invalid desktop_version `~6`; expected major versions with optional operators, such as \"<6\", \">=6\" or \">=40, <45\"",
    );
    when_error(
        r#"{ distro = "arch linux" }"#,
        "3:19: invalid distro name `arch linux`; use letters, digits, `.`, `_` and `-`",
    );
    when_error(
        r#"{ desktop = [] }"#,
        "3:20: empty list for `desktop` matches nothing",
    );
}

#[test]
fn feature() {
    let cfg = when(r#"{ feature = "browser_shortcuts" }"#);
    let c = condition(&cfg);
    let mut w = World::new();
    assert!(w.matches(c));
    w.features.set(Feature::BrowserShortcuts, false);
    assert!(!w.matches(c));
    let found = when_errors(r#"{ feature = "browsers" }"#);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with(
            "settings.toml:3:20: unknown feature `browsers`; expected one of: macos_globals,"
        ),
        "{found:?}"
    );
}

#[test]
fn setting_table() {
    let cfg = when(r#"{ setting = { capslock_mode = "esc_and_cmd", multi_lang = true } }"#);
    let c = condition(&cfg);
    let mut w = World::new();
    assert!(!w.matches(c));
    w.settings
        .set(Setting::CapslockMode, SettingValue::Choice("esc_and_cmd"))
        .unwrap();
    assert!(!w.matches(c));
    w.settings.multi_lang = true;
    assert!(w.matches(c));
    when_error(
        r#"{ setting = { capslock = "x" } }"#,
        "3:22: unknown setting `capslock`; expected one of: capslock_mode, option_chars, forced_numpad, altgr_on_menu_key, media_arrows_fix, multi_lang, enter_is_cmd, l_cmd_tap_is_super, l_opt_tap_is_super, sublime_in_vscode, kbtype_override, pc_layout",
    );
    when_error(
        r#"{ setting = { option_chars = "uk" } }"#,
        "3:37: `uk` is not a value of `option_chars`; expected one of: off, us, abc",
    );
    when_error(
        r#"{ setting = { multi_lang = "yes" } }"#,
        "3:35: expected true or false, found a string",
    );
}

#[test]
fn setting_value_lists_are_any_of() {
    let cfg =
        when(r#"{ setting = { capslock_mode = ["esc_and_lctrl", "esc_and_lctrl_role_swap"] } }"#);
    let c = condition(&cfg);
    let mut w = World::new();
    assert!(!w.matches(c));
    for mode in ["esc_and_lctrl", "esc_and_lctrl_role_swap"] {
        w.settings
            .set(Setting::CapslockMode, SettingValue::Choice(mode))
            .unwrap();
        assert!(w.matches(c), "{mode}");
    }
    assert_eq!(c.setting()[0].1.len(), 2);
    when_error(
        r#"{ setting = { capslock_mode = ["caps", "nope"] } }"#,
        "3:47: `nope` is not a value of `capslock_mode`; expected one of: caps, caps_and_cmd, cmd, esc_and_cmd, esc_and_lctrl, esc_and_lctrl_role_swap, lctrl_role_swap",
    );
    when_error(
        r#"{ setting = { multi_lang = [] } }"#,
        "3:35: empty list for `multi_lang` matches nothing",
    );
}

#[test]
fn leds() {
    let cfg = when("{ numlock = true, capslock = false }");
    let c = condition(&cfg);
    let mut w = World::new();
    assert!(!w.matches(c));
    w.numlock = true;
    assert!(w.matches(c));
    w.capslock = true;
    assert!(!w.matches(c));
    when_error(
        "{ numlock = 1 }",
        "3:20: expected true or false, found an integer",
    );
}

#[test]
fn state_table() {
    let cfg = when(r#"{ state = { rename = false, dk = "acute" } }"#);
    let c = condition(&cfg);
    let states = cfg.states();
    let mut w = World::new();
    w.state = states.defaults();
    assert!(!w.matches(c));
    w.state[states.find("rename").unwrap().index()] = StateValue::Bool(false);
    w.state[states.find("dk").unwrap().index()] = StateValue::Str("acute".into());
    assert!(w.matches(c));
    when_error(
        r#"{ state = { nope = true } }"#,
        "3:20: unknown state variable `nope`; declare it in settings.toml as [state.nope]",
    );
    when_error(
        r#"{ state = { rename = "on" } }"#,
        "3:29: expected a boolean for state `rename`, found a string",
    );
    when_error(
        r#"{ state = { dk = false } }"#,
        "3:25: expected a string for state `dk`, found a boolean",
    );
}

#[test]
fn state_value_lists_are_any_of() {
    let cfg = when(r#"{ state = { dk = ["´", "¨"] } }"#);
    let c = condition(&cfg);
    let id = cfg.states().find("dk").unwrap();
    let mut w = World::new();
    w.state = cfg.states().defaults();
    assert!(!w.matches(c), "nothing pending");
    for accent in ["´", "¨"] {
        w.state[id.index()] = StateValue::Str(accent.into());
        assert!(w.matches(c), "{accent}");
    }
    w.state[id.index()] = StateValue::Str("`".into());
    assert!(!w.matches(c));
    when_error(
        r#"{ state = { dk = ["a", 1] } }"#,
        "3:31: expected a string for state `dk`, found an integer",
    );
    when_error(
        r#"{ state = { rename = [] } }"#,
        "3:29: empty list for `rename` matches nothing",
    );
}

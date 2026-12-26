//! Whole-config behavior: error order across files, no cascades from a
//! broken file, and no partial results.

mod common;

use cabbie_config::Config;
use common::*;

const KEYMAP_USING_BOTH: &str = "[[keymap]]\nname = \"k\"\nwhen = { app = \"@terms\", state = { rename = true } }\n[keymap.map]\nA = { set = \"rename\", value = false }\n";

#[test]
fn errors_come_in_file_order() {
    let found = errors(&[
        ("keymaps/b.toml", "[[keymap]]\nfrob = 1\nname = \"b\"\n"),
        ("keymaps/a.toml", "[[keymap]]\n"),
        ("modmaps/m.toml", "[[modmap]]\n"),
        ("settings.toml", "nope = 1\n"),
        ("groups.toml", "[app]\nx = 1\n"),
    ]);
    assert_eq!(
        found,
        [
            "groups.toml:2:5: expected a pattern string, `@group` or app rule table, found an integer",
            "settings.toml:1:1: unknown key `nope` in settings.toml; expected launcher, features, settings, state, timeouts, throttle, screen_focus, devices, notifications",
            "modmaps/m.toml:1:1: a modmap needs a `name`",
            "keymaps/b.toml:2:1: unknown key `frob` in a keymap; expected name, when, map",
            "keymaps/a.toml:1:1: a keymap needs a `name`",
        ],
        "keymap files keep the order the sources give them"
    );
}

#[test]
fn references_into_a_broken_groups_file_do_not_cascade() {
    let found = errors(&[
        ("groups.toml", "[app]\nterms = \"(\"\n"),
        ("settings.toml", "[state.rename]\ndefault = true\n"),
        ("keymaps/k.toml", KEYMAP_USING_BOTH),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("groups.toml:2:9: invalid pattern"),
        "{found:?}"
    );
}

#[test]
fn references_into_a_settings_file_with_syntax_errors_do_not_cascade() {
    let found = errors(&[
        ("groups.toml", "[app]\nterms = \"kitty\"\n"),
        ("settings.toml", "[state.rename\n"),
        ("keymaps/k.toml", KEYMAP_USING_BOTH),
        (
            "modmaps/m.toml",
            "[[modmap]]\nname = \"m\"\nwhen = { state = { rename = true } }\n",
        ),
    ]);
    assert!(!found.is_empty());
    assert!(
        found
            .iter()
            .all(|e| e.starts_with("settings.toml:1:") && e.contains("invalid TOML")),
        "{found:?}"
    );
}

#[test]
fn a_broken_state_declaration_does_not_cascade() {
    let found = errors(&[
        ("groups.toml", "[app]\nterms = \"kitty\"\n"),
        ("settings.toml", "[state.rename]\nreset = \"app_change\"\n"),
        ("keymaps/k.toml", KEYMAP_USING_BOTH),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("settings.toml:1:"), "{found:?}");
}

#[test]
fn unknown_references_from_keymaps_are_located() {
    assert_eq!(
        errors(&[("keymaps/k.toml", KEYMAP_USING_BOTH)]),
        [
            "keymaps/k.toml:3:16: unknown group `@terms`",
            "keymaps/k.toml:3:36: unknown state variable `rename`; declare it in settings.toml as [state.rename]",
            "keymaps/k.toml:5:13: unknown state variable `rename`; declare it in settings.toml as [state.rename]",
        ]
    );
}

#[test]
fn a_failed_load_has_no_side_effects() {
    let good = sources(&[
        ("groups.toml", "[app]\nterms = \"kitty\"\n"),
        ("settings.toml", "[state.rename]\ndefault = true\n"),
        ("keymaps/k.toml", KEYMAP_USING_BOTH),
    ]);
    let mut bad = good.clone();
    bad.keymaps[0].text.push_str("B = \"Nope\"\n");
    let before = good.clone();
    let first = Config::from_sources(&good).unwrap();
    let err = Config::from_sources(&bad).unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(
        err.first().to_string(),
        "keymaps/k.toml:6:6: unknown key `Nope`"
    );
    let again = Config::from_sources(&good).unwrap();
    assert_eq!(good, before, "sources are not modified");
    assert_eq!(first.keymaps().len(), again.keymaps().len());
    assert_eq!(first.states().len(), again.states().len());
    assert_eq!(
        format!("{:?}", first.keymaps()[0].entries().collect::<Vec<_>>()),
        format!("{:?}", again.keymaps()[0].entries().collect::<Vec<_>>())
    );
}

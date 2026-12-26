//! `groups.toml`: app and title groups, references between groups, errors.

mod common;

use std::sync::Arc;

use cabbie_config::{Focus, GroupKind};
use common::*;

fn app(wm_class: &str, title: &str) -> Focus {
    Focus {
        app_id: String::new(),
        wm_class: wm_class.into(),
        title: title.into(),
    }
}

fn groups_errors(text: &str) -> Vec<String> {
    errors(&[("groups.toml", text)])
}

#[test]
fn app_groups_define_and_nest_in_any_order() {
    let cfg = load(&[(
        "groups.toml",
        r#"
[app]
browsers = ["@browsers_firefox", "@browsers_chrome", "discord"]
browsers_firefox = ["firefox", "firefox_.*", "librewolf"]
browsers_chrome = "google-chrome"
empty = []
"#,
    )]);
    let browsers = cfg.group("browsers").unwrap();
    assert_eq!(browsers.kind(), GroupKind::App);
    for class in [
        "Firefox",
        "firefox_dev",
        "LibreWolf",
        "google-chrome",
        "discord",
    ] {
        assert!(browsers.matcher().matches_app(&app(class, "")), "{class}");
    }
    assert!(!browsers.matcher().matches_app(&app("chromium", "")));
    assert!(
        !cfg.group("empty")
            .unwrap()
            .matcher()
            .matches_app(&app("x", ""))
    );
    assert_eq!(cfg.groups().iter().count(), 4);
    assert!(cfg.group("nope").is_none());
}

#[test]
fn title_groups() {
    let cfg = load(&[(
        "groups.toml",
        "[title]\ncompose = [\"Write:.*\", \"@more\"]\nmore = \"Compose:.*\"\n",
    )]);
    let compose = cfg.group("compose").unwrap();
    assert_eq!(compose.kind(), GroupKind::Title);
    assert!(compose.matcher().matches_text("Write: (no subject)"));
    assert!(compose.matcher().matches_text("compose: hi"));
    assert!(!compose.matcher().matches_text("Inbox"));
}

#[test]
fn a_group_is_compiled_once_and_shared() {
    let cfg = load(&[(
        "groups.toml",
        "[app]\na = [\"@base\"]\nb = [\"@base\", \"x\"]\nbase = \"y\"\n",
    )]);
    let base = cfg.groups().get("base").unwrap();
    for name in ["a", "b"] {
        let via = cfg.group(name).unwrap().matcher().groups().next().unwrap();
        assert!(Arc::ptr_eq(via, base), "{name} shares @base");
    }
}

#[test]
fn app_rules_combine_app_and_title() {
    let cfg = load(&[(
        "groups.toml",
        r#"
[app]
remotes = ["anydesk", { app = "org.remmina.Remmina", not_title = "Remmina Remote Desktop Client" }]
dialogs = [{ app = ".*nautilus", title = "@prefs" }, { app = "@remotes", not_app = "anydesk", title = "x" }]
[title]
prefs = ["preferences", ".*properties"]
"#,
    )]);
    let remotes = cfg.group("remotes").unwrap().matcher();
    assert!(remotes.matches_app(&app("org.remmina.Remmina", "work - RDP")));
    assert!(!remotes.matches_app(&app("org.remmina.Remmina", "Remmina Remote Desktop Client")));
    assert!(remotes.matches_app(&app("AnyDesk", "")));
    let dialogs = cfg.group("dialogs").unwrap().matcher();
    assert!(dialogs.matches_app(&app("org.gnome.Nautilus", "File Properties")));
    assert!(!dialogs.matches_app(&app("org.gnome.Nautilus", "Home")));
    assert!(dialogs.matches_app(&app("org.remmina.Remmina", "x")));
    assert!(!dialogs.matches_app(&app("anydesk", "x")));
}

#[test]
fn kinds_cannot_be_mixed() {
    assert_eq!(
        groups_errors(
            "[app]\na = \"@t\"\nr = [{ title = \"@a2\" }]\na2 = \"x\"\n[title]\nt = \"Write:.*\"\nt2 = [\"@a2\", { app = \"x\" }]\n"
        ),
        [
            "groups.toml:2:5: `@t` is a title group; use it with title or not_title",
            "groups.toml:3:16: `@a2` is an app group; use it with app or not_app",
            "groups.toml:7:7: `@a2` is an app group; use it with app or not_app",
            "groups.toml:7:14: app rule tables only work in `app`, `not_app` and app groups",
        ]
    );
}

#[test]
fn a_name_is_defined_once() {
    assert_eq!(
        groups_errors("[app]\nx = \"a\"\n[title]\nx = \"b\"\n"),
        ["groups.toml:4:1: group `x` is defined under both [app] and [title]"]
    );
}

#[test]
fn groups_live_under_app_or_title() {
    assert_eq!(
        groups_errors("terminals = [\"kitty\"]\n[app]\nx = \"y\"\n"),
        [
            "groups.toml:1:1: unknown key `terminals` in groups.toml (groups go under [app] or [title]); expected app, title"
        ]
    );
    assert_eq!(
        groups_errors("app = 1\n"),
        ["groups.toml:1:7: expected a table, found an integer"]
    );
}

#[test]
fn unknown_group_reference() {
    assert_error(
        &[("groups.toml", "[app]\na = [\"x\", \"@nope\"]\n")],
        "groups.toml:2:11: unknown group `@nope`",
    );
}

#[test]
fn cycles_are_reported_once() {
    assert_error(
        &[("groups.toml", "[app]\na = \"@b\"\nb = [\"x\", \"@a\"]\n")],
        "groups.toml:3:11: groups refer to each other in a cycle: `@a` → `@b` → `@a`",
    );
    assert_error(
        &[("groups.toml", "[title]\nself = \"@self\"\n")],
        "groups.toml:2:8: groups refer to each other in a cycle: `@self` → `@self`",
    );
}

#[test]
fn invalid_patterns_are_located() {
    let found = groups_errors(
        "[app]\nok = \"fine\"\nbad = [\"good\", \"(unclosed\"]\nlook = 'jetbrains-(?!.*toolbox).*'\n",
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].starts_with("groups.toml:3:16: invalid pattern `(unclosed`: "),
        "{}",
        found[0]
    );
    assert!(
        found[1].starts_with("groups.toml:4:8: invalid pattern `jetbrains-(?!.*toolbox).*`: "),
        "{}",
        found[1]
    );
    assert!(found[1].contains("look-around"), "{}", found[1]);
}

#[test]
fn a_reference_to_a_broken_group_is_not_a_second_error() {
    let found = groups_errors("[app]\na = \"(\"\nb = \"@a\"\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("groups.toml:2:5: invalid pattern"),
        "{found:?}"
    );
}

#[test]
fn malformed_entries() {
    assert_eq!(
        groups_errors(
            r#"[app]
"bad name" = "x"
n = 5
e = ""
r = [{}]
k = [{ app = "x", class = "y" }]
t = [[ "nested" ]]
nest = [{ app = [{ app = "x" }] }]
[title]
num = [1]
"#
        ),
        [
            "groups.toml:2:1: invalid group name `bad name`; use letters, digits and `_`",
            "groups.toml:3:5: expected a pattern string, `@group` or app rule table, found an integer",
            "groups.toml:4:5: empty pattern",
            "groups.toml:5:6: an app rule needs at least one of app, not_app, title, not_title",
            "groups.toml:6:19: unknown key `class` in app rule; expected app, not_app, title, not_title",
            "groups.toml:7:6: expected a pattern string, `@group` or app rule table, found an array",
            "groups.toml:8:18: an app rule cannot hold another app rule",
            "groups.toml:10:8: expected a pattern string or `@group`, found an integer",
        ]
    );
}

#[test]
fn syntax_errors_are_all_reported_and_stop_semantic_checks() {
    let found = groups_errors("[app]\na = \"@nope\"\nb = \nc = 'x\n");
    assert!(found.len() >= 2, "{found:?}");
    assert!(
        found.iter().all(|e| e.contains("invalid TOML: ")),
        "{found:?}"
    );
    assert!(found[0].starts_with("groups.toml:3:"), "{found:?}");
    assert!(
        !found.iter().any(|e| e.contains("unknown group")),
        "{found:?}"
    );
}

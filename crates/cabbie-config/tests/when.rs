//! Every `when` key: what it matches, and where its errors point.
//! Each clause is the `when` of a timeout override at line 3, column 8.

mod common;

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
fn empty_clause_always_matches() {
    let cfg = when("{}");
    assert!(condition(&cfg).is_always());
    assert!(World::new().matches(condition(&cfg)));
}

#[test]
fn app_pattern_list_and_group() {
    let cfg = when(r#"{ app = "@terminals" }"#);
    let c = condition(&cfg);
    assert!(!c.is_always());
    assert!(World::new().app("org.gnome.Ptyxis").matches(c));
    assert!(!World::new().app("firefox").matches(c));
    assert!(!World::new().matches(c), "no focus matches no app pattern");

    let cfg = when(r#"{ app = ["firefox", "@terminals"], not_app = "kit.*" }"#);
    let c = condition(&cfg);
    assert!(World::new().app("Firefox").matches(c));
    assert!(World::new().app("org.gnome.Ptyxis").matches(c));
    assert!(!World::new().app("kitty").matches(c), "not_app wins");

    let cfg = when(r#"{ not_app = "firefox" }"#);
    assert!(
        World::new().matches(condition(&cfg)),
        "not_app holds with no focus"
    );
}

#[test]
fn app_rules_through_groups() {
    let cfg = when(r#"{ app = "@remotes" }"#);
    let c = condition(&cfg);
    assert!(World::new().app("remmina").title("host").matches(c));
    assert!(!World::new().app("remmina").title("Main").matches(c));
}

#[test]
fn title_and_not_title() {
    let cfg = when(r#"{ app = "thunderbird", title = "@compose" }"#);
    let c = condition(&cfg);
    assert!(
        World::new()
            .app("thunderbird")
            .title("Write: (no subject)")
            .matches(c)
    );
    assert!(!World::new().app("thunderbird").title("Inbox").matches(c));
    let cfg = when(r#"{ not_title = ["Inbox.*", "Prefs"] }"#);
    let c = condition(&cfg);
    assert!(World::new().title("Drafts").matches(c));
    assert!(!World::new().title("inbox - x").matches(c));
}

#[test]
fn group_kinds_and_rules_by_position() {
    when_error(
        r#"{ title = "@remotes" }"#,
        "3:18: `@remotes` is an app group; use it with app or not_app",
    );
    when_error(
        r#"{ not_app = ["x", "@compose"] }"#,
        "3:26: `@compose` is a title group; use it with title or not_title",
    );
    when_error(
        r#"{ not_title = [{ app = "x" }] }"#,
        "3:23: app rule tables only work in `app`, `not_app` and app groups",
    );
    when_error(
        r#"{ device = "@terminals" }"#,
        "3:19: `device` takes patterns, not groups",
    );
    when_error(
        r#"{ device = [1] }"#,
        "3:20: expected a pattern string, found an integer",
    );
    // Inline rules work directly under app.
    let cfg = when(r#"{ app = [{ app = "x", title = "@compose" }] }"#);
    let c = condition(&cfg);
    assert!(World::new().app("x").title("Write: y").matches(c));
    assert!(!World::new().app("x").title("y").matches(c));
}

#[test]
fn device_and_not_device() {
    let cfg = when(r#"{ device = "Apple.*", not_device = ".*Mouse" }"#);
    let c = condition(&cfg);
    let mut w = World::new();
    w.device = "Apple Internal Keyboard".into();
    assert!(w.matches(c));
    w.device = "Apple Magic Mouse".into();
    assert!(!w.matches(c));
    w.device = "AT Translated Set 2 keyboard".into();
    assert!(!w.matches(c));
}

#[test]
fn unknown_keys_and_shapes() {
    when_error(
        r#"{ class = "x" }"#,
        "3:10: unknown key `class` in when; expected app, not_app, title, not_title, device, not_device, kbtype, context, desktop, distro, desktop_version, feature, setting, numlock, capslock, state",
    );
    when_error(r#""firefox""#, "3:8: expected a table, found a string");
    when_error(
        r#"{ app = [] }"#,
        "3:16: empty list for `app` matches nothing",
    );
    when_error(r#"{ app = "@nope" }"#, "3:16: unknown group `@nope`");
    when_error(
        r#"{ app = "a)|(b" }"#,
        "3:16: invalid pattern `a)|(b`: unopened group",
    );
}

#[test]
fn several_errors_in_one_clause_are_all_reported_in_order() {
    let found = when_errors(r#"{ kbtype = "x", app = "@nope", numlock = 2 }"#);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].starts_with("settings.toml:3:19: unknown kbtype"));
    assert!(found[1].starts_with("settings.toml:3:30: unknown group"));
    assert!(found[2].starts_with("settings.toml:3:49: expected true or false"));
}

//! Unit tests for `cabbie test` argument parsing.

use super::*;

fn test_args(app: &str, title: Option<&str>, kbtype: Option<&str>, combo: &str) -> Command {
    Command::Test(Box::new(TestArgs {
        app: app.into(),
        title: title.map(Into::into),
        kbtype: kbtype.map(Into::into),
        steps: vec![combo.into()],
        ..TestArgs::default()
    }))
}

fn parsed(list: &[&str]) -> TestArgs {
    match ok(list) {
        Command::Test(t) => *t,
        other => panic!("{list:?} parsed as {other:?}"),
    }
}

#[test]
fn test_minimal_and_full() {
    assert_eq!(
        ok(&["test", "--app", "firefox", "Cmd-W"]),
        test_args("firefox", None, None, "Cmd-W")
    );
    assert_eq!(
        ok(&[
            "test",
            "--app",
            "thunderbird",
            "--title",
            "Write: (no subject)",
            "--kbtype",
            "apple",
            "Cmd-W"
        ]),
        test_args(
            "thunderbird",
            Some("Write: (no subject)"),
            Some("apple"),
            "Cmd-W"
        )
    );
}

#[test]
fn test_flags_and_combo_in_any_order() {
    assert_eq!(
        ok(&["test", "Cmd-Q", "--kbtype", "ibm", "--app", "kitty"]),
        test_args("kitty", None, Some("ibm"), "Cmd-Q")
    );
    assert_eq!(
        ok(&["test", "--title", "t", "Cmd-A", "--app", "a"]),
        test_args("a", Some("t"), None, "Cmd-A")
    );
}

#[test]
fn test_flag_values_are_taken_verbatim() {
    assert_eq!(
        ok(&["test", "--app", "x", "--title", "-dash-", "C"]),
        test_args("x", Some("-dash-"), None, "C")
    );
    assert_eq!(
        ok(&["test", "--app", "", "C"]),
        test_args("", None, None, "C")
    );
}

#[test]
fn test_takes_several_combos_in_order() {
    // Multi-step cases (a dead key, then the key it composes with) are
    // why a second combo is a step, not an error.
    let t = parsed(&[
        "test", "--app", "a", "Option-E", "--taps", "2", "E", "keys:E",
    ]);
    assert_eq!(t.steps, ["Option-E", "E", "keys:E"]);
    assert_eq!(t.taps.as_deref(), Some("2"));
}

#[test]
fn test_every_single_value_flag() {
    let t = parsed(&[
        "test",
        "--app",
        "a",
        "--app-id",
        "id",
        "--device",
        "dev",
        "--desktop",
        "GNOME",
        "--distro",
        "fedora",
        "--desktop-version",
        "47",
        "--numlock",
        "on",
        "--capslock",
        "off",
        "--taps",
        "3",
        "C",
    ]);
    assert_eq!(
        t,
        TestArgs {
            app: "a".into(),
            app_id: Some("id".into()),
            device: Some("dev".into()),
            desktop: Some("GNOME".into()),
            distro: Some("fedora".into()),
            desktop_version: Some("47".into()),
            numlock: Some("on".into()),
            capslock: Some("off".into()),
            taps: Some("3".into()),
            steps: vec!["C".into()],
            ..TestArgs::default()
        }
    );
}

#[test]
fn test_repeatable_flags_keep_their_order() {
    let t = parsed(&[
        "test",
        "--app",
        "a",
        "--setting",
        "multi_lang=true",
        "--feature",
        "x=on",
        "--setting",
        "pc_layout=position",
        "--state",
        "dk=´",
        "--state",
        "flag=false",
        "--feature",
        "y=off",
        "C",
    ]);
    assert_eq!(t.settings, ["multi_lang=true", "pc_layout=position"]);
    assert_eq!(t.features, ["x=on", "y=off"]);
    assert_eq!(t.states, ["dk=´", "flag=false"]);
}

#[test]
fn test_requires_app_and_combo() {
    assert_eq!(
        err(&["test", "Cmd-W"]),
        ParseError::MissingRequired {
            command: "test",
            what: "`--app <class>`"
        }
    );
    assert_eq!(
        err(&["test", "--app", "firefox"]),
        ParseError::MissingRequired {
            command: "test",
            what: "a combo"
        }
    );
    assert!(matches!(err(&["test"]), ParseError::MissingRequired { .. }));
}

#[test]
fn test_rejects_missing_values_duplicates_and_unknown_flags() {
    let once = [
        "--app",
        "--app-id",
        "--title",
        "--kbtype",
        "--device",
        "--desktop",
        "--distro",
        "--desktop-version",
        "--numlock",
        "--capslock",
        "--taps",
    ];
    for flag in once {
        assert_eq!(err(&["test", "C", flag]), ParseError::MissingValue { flag });
        assert_eq!(
            err(&["test", flag, "a", flag, "b", "C"]),
            ParseError::DuplicateFlag { flag }
        );
    }
    for flag in ["--setting", "--feature", "--state"] {
        assert_eq!(err(&["test", "C", flag]), ParseError::MissingValue { flag });
    }
    for bad in ["--app=a", "--context", "-x"] {
        assert_eq!(
            err(&["test", "--app", "a", bad, "C"]),
            ParseError::UnexpectedArgument {
                command: "test",
                arg: bad.into()
            }
        );
    }
}

#[test]
fn test_rejects_non_utf8_values() {
    let mut list = args(&["test", "--app"]);
    list.push(non_utf8());
    list.push("C".into());
    assert!(matches!(parse(list), Err(ParseError::NotUnicode(_))));
}

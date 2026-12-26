use super::*;

mod test_command;

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

fn ok(list: &[&str]) -> Command {
    parse(args(list)).unwrap_or_else(|e| panic!("{list:?} rejected: {e}"))
}

fn err(list: &[&str]) -> ParseError {
    match parse(args(list)) {
        Ok(c) => panic!("{list:?} accepted as {c:?}"),
        Err(e) => e,
    }
}

fn non_utf8() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(vec![b'f', 0xff, b'o'])
}

#[test]
fn bare_subcommands() {
    assert_eq!(ok(&["serve"]), Command::Serve);
    assert_eq!(ok(&["devices"]), Command::Devices);
    assert_eq!(ok(&["context"]), Command::Context);
    assert_eq!(
        ok(&["doctor"]),
        Command::Doctor {
            non_interactive: false
        }
    );
}

#[test]
fn bare_subcommands_reject_extra_arguments() {
    for cmd in ["serve", "devices", "context", "doctor"] {
        assert_eq!(
            err(&[cmd, "extra"]),
            ParseError::UnexpectedArgument {
                command: cmd,
                arg: "extra".into()
            }
        );
        assert!(matches!(
            err(&[cmd, "--verbose"]),
            ParseError::UnexpectedArgument { .. }
        ));
    }
}

#[test]
fn names_round_trip() {
    for cmd in ["serve", "devices", "check", "context", "doctor"] {
        assert_eq!(ok(&[cmd]).name(), cmd);
    }
    assert_eq!(ok(&["test", "--app", "a", "b"]).name(), "test");
    assert_eq!(Command::Help.name(), "help");
    assert_eq!(Command::Version.name(), "version");
}

#[test]
fn missing_and_unknown_commands() {
    assert_eq!(err(&[]), ParseError::MissingCommand);
    assert_eq!(err(&["serv"]), ParseError::UnknownCommand("serv".into()));
    assert_eq!(err(&["SERVE"]), ParseError::UnknownCommand("SERVE".into()));
    assert_eq!(err(&[""]), ParseError::UnknownCommand(String::new()));
    assert_eq!(err(&["--app"]), ParseError::UnknownCommand("--app".into()));
}

#[test]
fn help_and_version() {
    for list in [
        &["-h"][..],
        &["--help"],
        &["--help", "serve"],
        &["doctor", "-h"],
    ] {
        assert_eq!(ok(list), Command::Help, "{list:?}");
    }
    assert_eq!(ok(&["check", "--help"]), Command::Help);
    assert_eq!(ok(&["check", "path", "-h"]), Command::Help);
    assert_eq!(ok(&["test", "--app", "x", "--help"]), Command::Help);
    assert_eq!(ok(&["-V"]), Command::Version);
    assert_eq!(ok(&["--version"]), Command::Version);
}

#[test]
fn check_with_and_without_path() {
    assert_eq!(ok(&["check"]), Command::Check { path: None });
    assert_eq!(
        ok(&["check", "keymaps/40-browsers.toml"]),
        Command::Check {
            path: Some("keymaps/40-browsers.toml".into())
        }
    );
    assert_eq!(
        ok(&["check", "./-odd.toml"]),
        Command::Check {
            path: Some("./-odd.toml".into())
        }
    );
}

#[test]
fn check_rejects_flags_and_second_path() {
    assert_eq!(
        err(&["check", "a", "b"]),
        ParseError::UnexpectedArgument {
            command: "check",
            arg: "b".into()
        }
    );
    assert_eq!(
        err(&["check", "--strict"]),
        ParseError::UnexpectedArgument {
            command: "check",
            arg: "--strict".into()
        }
    );
}

#[test]
fn check_accepts_non_utf8_path_once() {
    let parsed = parse(vec!["check".into(), non_utf8()]).unwrap();
    assert_eq!(
        parsed,
        Command::Check {
            path: Some(non_utf8().into())
        }
    );
    let second = parse(vec!["check".into(), "a".into(), non_utf8()]).unwrap_err();
    assert!(matches!(
        second,
        ParseError::UnexpectedArgument {
            command: "check",
            ..
        }
    ));
}

#[test]
fn non_utf8_text_arguments_are_rejected() {
    assert_eq!(
        parse(vec![non_utf8()]),
        Err(ParseError::NotUnicode(non_utf8()))
    );
    assert_eq!(
        parse(vec!["serve".into(), non_utf8()]),
        Err(ParseError::NotUnicode(non_utf8()))
    );
    assert_eq!(
        parse(vec!["test".into(), "--app".into(), non_utf8(), "C".into()]),
        Err(ParseError::NotUnicode(non_utf8()))
    );
    assert_eq!(
        parse(vec!["test".into(), "--app".into(), "a".into(), non_utf8()]),
        Err(ParseError::NotUnicode(non_utf8()))
    );
}

#[test]
fn error_messages() {
    let cases = [
        (ParseError::MissingCommand, "no command given"),
        (
            ParseError::UnknownCommand("x".into()),
            "unknown command `x`",
        ),
        (
            ParseError::UnexpectedArgument {
                command: "check",
                arg: "b".into(),
            },
            "unexpected argument `b` for `check`",
        ),
        (
            ParseError::MissingValue { flag: "--app" },
            "`--app` needs a value",
        ),
        (
            ParseError::DuplicateFlag { flag: "--title" },
            "`--title` given more than once",
        ),
        (
            ParseError::MissingRequired {
                command: "test",
                what: "a combo",
            },
            "`test` needs a combo",
        ),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn doctor_non_interactive_flag() {
    assert_eq!(
        ok(&["doctor", "--non-interactive"]),
        Command::Doctor {
            non_interactive: true
        }
    );
    assert_eq!(
        ok(&["doctor", "--non-interactive", "--help"]),
        Command::Help
    );
    assert_eq!(
        err(&["doctor", "--non-interactive", "--non-interactive"]),
        ParseError::DuplicateFlag {
            flag: "--non-interactive"
        }
    );
    assert_eq!(
        err(&["doctor", "--non-interactive", "x"]),
        ParseError::UnexpectedArgument {
            command: "doctor",
            arg: "x".into()
        }
    );
    assert_eq!(
        err(&["doctor", "--noninteractive"]).to_string(),
        "unexpected argument `--noninteractive` for `doctor`"
    );
}

#[test]
fn doctor_rejects_non_utf8() {
    let list = vec![OsString::from("doctor"), non_utf8()];
    assert!(matches!(parse(list), Err(ParseError::NotUnicode(_))));
}

#[test]
fn not_unicode_message_shows_lossy_argument() {
    let message = ParseError::NotUnicode(non_utf8()).to_string();
    assert!(message.starts_with("argument "), "{message}");
    assert!(message.ends_with(" is not valid UTF-8"), "{message}");
}

#[test]
fn usage_lists_every_subcommand() {
    for cmd in [
        "serve",
        "devices",
        "check [path]",
        "test --app",
        "context",
        "doctor [--non-interactive]",
    ] {
        assert!(USAGE.contains(cmd), "usage is missing {cmd}");
    }
}

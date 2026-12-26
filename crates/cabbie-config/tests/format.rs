//! The `format` version of each kind of config file (`settings.toml`,
//! `groups.toml`, keymap and modmap files): none and 1 read the same, and
//! any other value is one error, at the value, naming the versions cabbie
//! reads, with nothing else of the file read.

mod common;
mod fixture;

use cabbie_config::{Config, FORMATS, check, load as load_tree};
use common::*;
use fixture::Fixture;

const SETTINGS: &str = "[features]\nfinder_mods = false\n\n[state.rename]\ndefault = true\n";
const GROUPS: &str = "[app]\nterms = \"kitty\"\n";
const KEYMAP: &str = "[[keymap]]\nname = \"k\"\nwhen = { app = \"@terms\", state = { rename = true } }\n[keymap.map]\nA = \"B\"\n";
const MODMAP: &str = "[[modmap]]\nname = \"m\"\n[modmap.map]\nCAPSLOCK = \"ESC\"\n";

/// The four kinds of file, each with the body it is tested with.
const KINDS: [(&str, &str); 4] = [
    ("settings.toml", SETTINGS),
    ("groups.toml", GROUPS),
    ("keymaps/50-k.toml", KEYMAP),
    ("modmaps/50-m.toml", MODMAP),
];

/// The whole tree, with `head` put in front of the file at `path`.
fn tree_with(path: &str, head: &str) -> Vec<(&'static str, String)> {
    KINDS
        .iter()
        .map(|&(p, body)| {
            let text = if p == path {
                format!("{head}{body}")
            } else {
                body.to_owned()
            };
            (p, text)
        })
        .collect()
}

fn borrowed<'a>(files: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
    files.iter().map(|(p, t)| (*p, t.as_str())).collect()
}

/// What a loaded config holds, for comparing two loads.
fn summary(c: &Config) -> String {
    format!(
        "{:?} {:?} {:?} {:?}",
        c.features(),
        c.states().iter().count(),
        c.keymaps(),
        c.modmaps()
    )
}

#[test]
fn cabbie_declares_format_1() {
    assert_eq!(FORMATS, [1]);
    assert_eq!(cabbie_config::FORMAT_KEY, "format");
}

#[test]
fn a_file_without_format_and_one_with_format_1_read_the_same() {
    for (path, _) in KINDS {
        for head in [
            "format = 1\n",
            "format = 1 # the version\n",
            "# a comment\nformat = 0x1\n",
        ] {
            // The same number of lines without `format`, so origins match.
            let padding = "#\n".repeat(head.lines().count());
            let plain = load(&borrowed(&tree_with(path, &padding)));
            assert!(!plain.keymaps().is_empty() && !plain.modmaps().is_empty());
            let versioned = load(&borrowed(&tree_with(path, head)));
            assert_eq!(summary(&versioned), summary(&plain), "{path} with {head:?}");
        }
    }
}

#[test]
fn every_file_of_a_tree_may_state_format_1() {
    let files: Vec<_> = KINDS
        .iter()
        .map(|&(p, body)| (p, format!("format = 1\n{body}")))
        .collect();
    let plain: Vec<_> = KINDS
        .iter()
        .map(|&(p, body)| (p, format!("#\n{body}")))
        .collect();
    let all = load(&borrowed(&files));
    assert_eq!(summary(&all), summary(&load(&borrowed(&plain))));
}

#[test]
fn an_unknown_format_is_one_error_naming_the_versions_read() {
    for (path, _) in KINDS {
        for written in ["2", "0", "-1", "+2", "10", "0x10", "1_000"] {
            let files = tree_with(path, &format!("format = {written}\n"));
            assert_eq!(
                errors(&borrowed(&files)),
                [format!(
                    "{path}:1:10: unsupported format {written}; this cabbie reads format 1"
                )],
                "{path} with format {written}"
            );
        }
    }
}

#[test]
fn a_format_that_is_not_an_integer_is_an_error() {
    let cases = [
        ("\"1\"", "a string"),
        ("1.0", "a float"),
        ("true", "a boolean"),
        ("[1]", "an array"),
        ("{ v = 1 }", "a table"),
        ("1979-05-27", "a date-time"),
    ];
    for (path, _) in KINDS {
        for (written, found) in cases {
            let files = tree_with(path, &format!("format = {written}\n"));
            assert_eq!(
                errors(&borrowed(&files)),
                [format!(
                    "{path}:1:10: `format` must be an integer, found {found}; this cabbie reads format 1"
                )],
                "{path} with format {written}"
            );
        }
    }
}

#[test]
fn a_file_of_an_unknown_format_is_not_read_any_further() {
    // The rest of each file is wrong for format 1; only the version is
    // reported, as for a file with a syntax error.
    let cases = [
        ("settings.toml", "[features]\nno_such = 1\n"),
        ("groups.toml", "[app]\nx = 1\n[elsewhere]\n"),
        ("keymaps/50-k.toml", "[[keymap]]\nfrob = 1\n"),
        ("modmaps/50-m.toml", "[[modmap]]\n"),
    ];
    for (path, body) in cases {
        let found = errors(&[(path, &format!("format = 3\n{body}"))]);
        assert_eq!(
            found,
            [format!(
                "{path}:1:10: unsupported format 3; this cabbie reads format 1"
            )]
        );
    }
}

#[test]
fn references_into_settings_or_groups_of_an_unknown_format_do_not_cascade() {
    // The keymap uses @terms and the state rename; neither is reported
    // unknown when the file declaring it could not be read.
    for path in ["settings.toml", "groups.toml"] {
        let files = tree_with(path, "format = 2\n");
        assert_eq!(
            errors(&borrowed(&files)),
            [format!(
                "{path}:1:10: unsupported format 2; this cabbie reads format 1"
            )]
        );
    }
}

#[test]
fn format_belongs_at_the_top_of_a_file() {
    assert_error(
        &[("settings.toml", "[settings]\nformat = 1\n")],
        "settings.toml:2:1: unknown setting `format`; expected one of: capslock_mode, option_chars, forced_numpad, altgr_on_menu_key, media_arrows_fix, multi_lang, enter_is_cmd, l_cmd_tap_is_super, l_opt_tap_is_super, sublime_in_vscode, kbtype_override, pc_layout",
    );
    assert_error(
        &[("keymaps/k.toml", "[[keymap]]\nname = \"k\"\nformat = 1\n")],
        "keymaps/k.toml:3:1: unknown key `format` in a keymap; expected name, when, map",
    );
}

#[test]
fn unknown_top_level_keys_are_reported_as_before() {
    // `format` is allowed at the top but is not listed among the keys.
    assert_error(
        &[("modmaps/m.toml", "format = 1\nnope = 1\n")],
        "modmaps/m.toml:2:1: unknown key `nope` in a modmap file (it holds [[modmap]] and [[multipurpose]] tables); expected modmap, multipurpose",
    );
}

#[test]
fn a_tree_on_disk_with_an_unknown_format_does_not_load() {
    let f = Fixture::new("format-tree");
    for (path, body) in KINDS {
        f.write(&format!("shipped/{path}"), format!("format = 1\n{body}"));
    }
    let roots = [f.path("shipped"), f.path("user")];
    assert!(load_tree(&roots).is_ok());
    f.write("user/keymaps/50-k.toml", format!("format = 2\n{KEYMAP}"));
    let e = load_tree(&roots).unwrap_err();
    assert_eq!(
        e.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [f.show(
            "{}/user/keymaps/50-k.toml:1:10: unsupported format 2; this cabbie reads format 1"
        )]
    );
}

#[test]
fn check_reports_an_unknown_format_in_a_tree_and_in_a_file() {
    let f = Fixture::new("format-check");
    for (path, body) in KINDS {
        f.write(&format!("keys/{path}"), body);
    }
    let roots = [f.path("keys")];
    assert!(check(&f.path("keys"), &roots).is_ok());
    let file = f.write("keys/groups.toml", format!("format = \"one\"\n{GROUPS}"));
    let expected = [f.show(
        "{}/keys/groups.toml:1:10: `format` must be an integer, found a string; this cabbie reads format 1",
    )];
    for target in [f.path("keys"), file] {
        let e = check(&target, &roots).unwrap_err();
        assert_eq!(
            e.iter().map(ToString::to_string).collect::<Vec<_>>(),
            expected,
            "{}",
            target.display()
        );
    }
}

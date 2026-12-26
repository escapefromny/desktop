//! `check`: one tree, or one file in the context of its tree.

mod fixture;

use cabbie_config::{Errors, check};
use fixture::*;

fn messages(e: Errors) -> Vec<String> {
    e.iter().map(ToString::to_string).collect()
}

/// A shipped and a user tree. The user shadows `40-x.toml` with a valid
/// file; the shipped one refers to the shipped state `rename` and group
/// `@terms`, and has an error of its own on line 4.
fn two_trees(test: &str) -> Fixture {
    let f = Fixture::new(test);
    f.write("shipped/settings.toml", "[state.rename]\ndefault = true\n");
    f.write("shipped/groups.toml", "[app]\nterms = \"kitty\"\n");
    f.write(
        "shipped/keymaps/40-x.toml",
        "[[keymap]]\nname = \"x\"\nwhen = { app = \"@terms\", state = { rename = true } }\nbogus = 1\n",
    );
    f.write("shipped/keymaps/50-other.toml", "[[keymap]]\n");
    f.write("user/keymaps/40-x.toml", named("mine"));
    f.write(
        "user/keymaps/10-ok.toml",
        "[[keymap]]\nname = \"ok\"\nwhen = { app = \"@terms\" }\n",
    );
    f
}

#[test]
fn a_directory_is_checked_as_its_own_tree() {
    let f = two_trees("dir");
    let found =
        messages(check(&f.path("shipped"), &[f.path("shipped"), f.path("user")]).unwrap_err());
    assert_eq!(
        found,
        [
            f.show("{}/shipped/keymaps/40-x.toml:4:1: unknown key `bogus` in a keymap; expected name, when, map"),
            f.show("{}/shipped/keymaps/50-other.toml:1:1: a keymap needs a `name`"),
        ]
    );
    let found = messages(check(&f.path("user"), &[f.path("shipped"), f.path("user")]).unwrap_err());
    assert_eq!(
        found,
        [f.show("{}/user/keymaps/10-ok.toml:3:16: unknown group `@terms`")],
        "the user tree alone has no groups.toml"
    );
}

#[test]
fn a_file_in_a_loaded_root_is_checked_in_the_merged_tree() {
    let f = two_trees("merged");
    let roots = [f.path("shipped"), f.path("user")];
    assert_eq!(
        check(&f.path("user/keymaps/10-ok.toml"), &roots).map_err(messages),
        Ok(()),
        "@terms resolves through the shipped groups.toml; 50-other's error is not this file's"
    );
    assert_eq!(
        messages(check(&f.path("shipped/keymaps/40-x.toml"), &roots).unwrap_err()),
        [f.show("{}/shipped/keymaps/40-x.toml:4:1: unknown key `bogus` in a keymap; expected name, when, map")],
        "a shadowed shipped file is still checked"
    );
    assert!(check(&f.path("user/keymaps/40-x.toml"), &roots).is_ok());
}

#[test]
fn a_file_outside_the_roots_is_checked_in_its_own_tree() {
    let f = two_trees("own");
    f.write("elsewhere/settings.toml", "[state.other]\ndefault = true\n");
    let file = f.write(
        "elsewhere/keymaps/k.toml",
        "[[keymap]]\nname = \"k\"\nwhen = { state = { other = true } }\n",
    );
    let roots = [f.path("shipped"), f.path("user")];
    assert!(check(&file, &roots).is_ok());
    let file = f.write(
        "elsewhere/modmaps/m.toml",
        "[[modmap]]\nname = \"m\"\nwhen = { state = { rename = true } }\n",
    );
    assert_eq!(
        messages(check(&file, &roots).unwrap_err()),
        [f.show("{}/elsewhere/modmaps/m.toml:3:20: unknown state variable `rename`; declare it in settings.toml as [state.rename]")]
    );
}

#[test]
fn settings_and_groups_files_are_checked_with_their_tree() {
    let f = two_trees("ctx");
    let roots = [f.path("shipped"), f.path("user")];
    assert!(check(&f.path("shipped/settings.toml"), &roots).is_ok());
    let groups = f.write("other/groups.toml", "[app]\nx = \"(\"\n");
    let found = messages(check(&groups, &roots).unwrap_err());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with(&f.show("{}/other/groups.toml:2:5: invalid pattern")));
}

#[test]
fn errors_in_settings_and_groups_are_reported_with_the_file() {
    let f = two_trees("ctxerr");
    f.write(
        "shipped/settings.toml",
        "frob = 1\n[state.rename]\ndefault = true\n",
    );
    let found = messages(
        check(
            &f.path("user/keymaps/10-ok.toml"),
            &[f.path("shipped"), f.path("user")],
        )
        .unwrap_err(),
    );
    assert_eq!(
        found,
        [f.show("{}/shipped/settings.toml:1:1: unknown key `frob` in settings.toml; expected launcher, features, settings, state, timeouts, throttle, screen_focus, devices, notifications")]
    );
}

#[test]
fn a_file_that_is_not_a_config_file() {
    let f = two_trees("notcfg");
    let stray = f.write("shipped/notes.toml", "");
    assert_eq!(
        messages(check(&stray, &[f.path("shipped")]).unwrap_err()),
        [f.show("{}/shipped/notes.toml: not a config file: expected settings.toml, groups.toml, or a file in keymaps/ or modmaps/")]
    );
}

#[test]
fn a_missing_path() {
    let f = Fixture::new("missingpath");
    assert_eq!(
        messages(check(&f.path("keymaps/nope.toml"), &[f.path("")]).unwrap_err()),
        [f.show("{}/keymaps/nope.toml: no such file or directory")]
    );
}

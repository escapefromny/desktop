//! `cabbie test` scenarios from flags, and the command's exit statuses.

use std::fs;
use std::path::{Path, PathBuf};

use cabbie_config::{Feature, KbType, Setting, SettingValue};
use cabbie_core::probe::{Keyboard, Step};

use super::*;

fn args(steps: &[&str]) -> TestArgs {
    TestArgs {
        app: "firefox".into(),
        steps: steps.iter().map(|s| s.to_string()).collect(),
        ..TestArgs::default()
    }
}

#[test]
fn defaults_are_an_apple_keyboard_and_nothing_else() {
    let s = scenario(&args(&["Cmd-W"])).unwrap();
    assert_eq!(s.focus.wm_class, "firefox");
    assert_eq!(s.focus.app_id, "firefox");
    assert_eq!(s.focus.title, "");
    assert_eq!(s.keyboard, Keyboard::Type(KbType::Apple));
    assert_eq!(s.device, probe::DEFAULT_DEVICE);
    assert_eq!(s.env, Default::default());
    assert_eq!((s.numlock, s.capslock, s.taps), (false, false, 1));
    assert!(s.settings.is_empty() && s.features.is_empty() && s.state.is_empty());
    assert_eq!(s.steps, [Step::Combo("Cmd-W".parse().unwrap())]);
}

#[test]
fn every_flag_reaches_the_scenario() {
    let t = TestArgs {
        app: "org.gnome.Ptyxis".into(),
        app_id: Some("ptyxis".into()),
        title: Some("~".into()),
        kbtype: Some("pc".into()),
        device: Some("Logitech K120".into()),
        desktop: Some("ubuntu:GNOME".into()),
        distro: Some("Ubuntu".into()),
        desktop_version: Some("47".into()),
        numlock: Some("on".into()),
        capslock: Some("on".into()),
        taps: Some("3".into()),
        settings: vec!["multi_lang=true".into(), "pc_layout=position".into()],
        features: vec!["browser_shortcuts=off".into()],
        states: vec!["dk=´".into()],
        steps: vec!["Option-E".into(), "keys:E".into()],
    };
    let s = scenario(&t).unwrap();
    assert_eq!(s.focus.app_id, "ptyxis");
    assert_eq!(s.focus.title, "~");
    assert_eq!(s.keyboard, Keyboard::Pc);
    assert_eq!(s.device, "Logitech K120");
    assert_eq!(s.env.desktop, "gnome");
    assert_eq!(s.env.distro, "ubuntu");
    assert_eq!(s.env.desktop_version, Some(47));
    assert_eq!((s.numlock, s.capslock, s.taps), (true, true, 3));
    assert_eq!(
        s.settings,
        [
            (Setting::MultiLang, SettingValue::Bool(true)),
            (Setting::PcLayout, SettingValue::Choice("position")),
        ]
    );
    assert_eq!(s.features, [(Feature::BrowserShortcuts, false)]);
    assert_eq!(s.state, [("dk".to_owned(), "´".to_owned())]);
    assert_eq!(s.steps.len(), 2);
    assert!(matches!(s.steps[1], Step::Keys(_)));
}

#[test]
fn bad_values_say_which_flag() {
    let bad = |f: fn(&mut TestArgs), want: &str| {
        let mut t = args(&["C"]);
        f(&mut t);
        assert_eq!(scenario(&t).unwrap_err(), want);
    };
    bad(
        |t| t.desktop_version = Some("46.1".into()),
        "`--desktop-version 46.1`: expected a major version number",
    );
    bad(
        |t| t.numlock = Some("yes".into()),
        "`--numlock yes`: expected on or off",
    );
    bad(
        |t| t.capslock = Some("".into()),
        "`--capslock `: expected on or off",
    );
    for taps in ["0", "101", "x", "-1"] {
        let mut t = args(&["C"]);
        t.taps = Some(taps.into());
        assert_eq!(
            scenario(&t).unwrap_err(),
            format!("`--taps {taps}`: expected a number from 1 to 100")
        );
    }
    bad(
        |t| t.settings.push("nope=1".into()),
        "unknown setting `nope`",
    );
    bad(
        |t| t.features.push("browser_shortcuts".into()),
        "`--feature browser_shortcuts`: expected name=value",
    );
    bad(
        |t| t.states.push("dk".into()),
        "`--state dk`: expected name=value",
    );
    // A bad combo carries the combo parser's own words after the step.
    assert!(
        scenario(&args(&["Hyper-C"]))
            .unwrap_err()
            .starts_with("`Hyper-C`: ")
    );
}

/// A config tree in a fresh directory, removed on drop.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str, files: &[(&str, &str)]) -> Tree {
        let dir = std::env::temp_dir().join(format!("cabbie-probe-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (rel, text) in files {
            let path = dir.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        Tree(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_in(tree: &Tree, t: &TestArgs) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = run(t, &[tree.path().to_path_buf()], &mut out, &mut err);
    (
        status,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn run_prints_the_report_for_the_loaded_tree() {
    let tree = Tree::new(
        "ok",
        &[(
            "keymaps/10-ff.toml",
            "[[keymap]]\nname = \"Firefox\"\nwhen = { app = \"firefox\" }\n[keymap.map]\n\"Cmd-W\" = \"Ctrl-F4\"\n",
        )],
    );
    let (status, out, err) = run_in(&tree, &args(&["Cmd-W"]));
    assert_eq!((status, err.as_str()), (0, ""));
    let keymap_line = format!(
        "  keymap: {}/keymaps/10-ff.toml:1:1 \"Firefox\": \"Cmd-W\" = \"Ctrl-F4\"\n",
        tree.path().display()
    );
    assert!(out.contains(&keymap_line), "{out}");
    assert!(out.contains("  output: Ctrl-F4\n"), "{out}");
}

#[test]
fn a_broken_tree_prints_its_errors_and_fails() {
    let tree = Tree::new(
        "bad",
        &[(
            "keymaps/k.toml",
            "[[keymap]]\nname = \"k\"\n[keymap.map]\n\"Cmd-Nope\" = \"A\"\n",
        )],
    );
    let (status, out, err) = run_in(&tree, &args(&["Cmd-W"]));
    assert_eq!(status, crate::EXIT_FAILURE);
    assert_eq!(out, "");
    assert_eq!(
        err,
        format!(
            "{}/keymaps/k.toml:4:6: unknown key `Nope`\n",
            tree.path().display()
        )
    );
}

#[test]
fn a_bad_flag_is_reported_before_the_tree_is_read() {
    let tree = Tree::new(
        "flag-first",
        &[(
            "keymaps/k.toml",
            "[[keymap]]\nname = \"k\"\n[keymap.map]\n\"Cmd-Nope\" = \"A\"\n",
        )],
    );
    let mut t = args(&["Cmd-W"]);
    t.kbtype = Some("mac".into());
    let (status, _, err) = run_in(&tree, &t);
    assert_eq!(status, crate::EXIT_USAGE);
    assert!(
        err.starts_with("cabbie test: unknown keyboard type `mac`"),
        "{err}"
    );
}

#[test]
fn state_the_config_does_not_declare_is_a_usage_error() {
    let tree = Tree::new(
        "state",
        &[("settings.toml", "[state.flag]\ndefault = true\n")],
    );
    let mut t = args(&["Cmd-W"]);
    t.states.push("nope=1".into());
    assert_eq!(
        run_in(&tree, &t),
        (
            crate::EXIT_USAGE,
            String::new(),
            "cabbie test: unknown state variable `nope`\n".into()
        )
    );
    t.states[0] = "flag=false".into();
    let (status, out, _) = run_in(&tree, &t);
    assert_eq!(status, 0);
    assert!(out.ends_with("state: flag = false\n"), "{out}");
}

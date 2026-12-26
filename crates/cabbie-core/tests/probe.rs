//! The `cabbie test` report: exact text, and the scenario parsers' errors.

mod common;

use cabbie_config::{Feature, Key, Setting, SettingValue, StateValue};
use cabbie_core::probe::{self, HEADER, Keyboard, Scenario, Step};
use common::*;

#[test]
fn the_whole_report_text() {
    let cfg = config(&[
        ("groups.toml", GROUPS),
        (
            "settings.toml",
            "[state.rename]\ndefault = true\n[state.dk]\ndefault = \"\"\n",
        ),
        (
            "modmaps/m.toml",
            "[[modmap]]\nname = \"pad\"\n[modmap.map]\nKP1 = \"F1\"\n",
        ),
        (
            "keymaps/t.toml",
            &keymap(
                "Files",
                "{ app = \"@filemanagers\" }",
                "\"Cmd-UP\" = \"Alt-UP\"\nF1 = [\"F2\", { sleep_ms = 20 }, { notify = \"a \\\"b\\\"\" }]",
            ),
        ),
    ]);
    let r = probe(
        &cfg,
        "org.gnome.Nautilus",
        &["Cmd-Up", "keys:KP1", "Shift-Cmd-C"],
    );
    let expected = format!(
        "{HEADER}
context: gui
kbtype: apple
step: Cmd-UP
  keymap: keymaps/t.toml:1:1 \"Files\": \"Cmd-UP\" = \"Alt-UP\"
  output: Alt-UP
  events: +LEFTALT*, +UP*, -UP*, -LEFTALT*
step: keys:KP1
  modmap: modmaps/m.toml:1:1 \"pad\": KP1 -> F1
  keymap: keymaps/t.toml:1:1 \"Files\": \"F1\" = [\"F2\", {{ sleep_ms = 20 }}, {{ notify = \"a \\\"b\\\"\" }}]
  output: F2, sleep(20), notify(\"a \\\"b\\\"\")
  events: +F2*, -F2*
step: Cmd-Shift-C
  defaults: Cmd-Shift-C
  output: Ctrl-Shift-C
  events: +LEFTCTRL, +LEFTSHIFT, +C, -C, -LEFTSHIFT, -LEFTCTRL
state: dk = \"\"
state: rename = true
"
    );
    assert_eq!(r.to_string(), expected);
}

#[test]
fn a_report_with_no_output_says_none() {
    let cfg = config(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Cmd-H\" = \"ignore\""),
    )]);
    let r = probe(&cfg, "x", &["Cmd-H"]);
    assert!(
        r.to_string().ends_with("  output: none\n  events: none\n"),
        "{r}"
    );
}

#[test]
fn stuck_keys_are_reported() {
    let mut report = probe(&config(&[]), "x", &["A"]);
    report.steps[0].stuck.push(Key::LEFTCTRL);
    assert!(report.to_string().contains("  stuck: LEFTCTRL\n"));
}

#[test]
fn steps_parse_as_combos_or_physical_keys() {
    assert_eq!(
        Scenario::step("keys:LEFTMETA+c").unwrap(),
        Step::Keys(vec![Key::LEFTMETA, Key::from_name("C").unwrap()])
    );
    assert_eq!(
        Scenario::step("Shift-Cmd-N").unwrap(),
        Step::Combo("Shift-Cmd-N".parse().unwrap())
    );
    let e = Scenario::step("keys:LEFTMETA+NOPE").unwrap_err();
    assert!(e.starts_with("`keys:LEFTMETA+NOPE`: "), "{e}");
    let e = Scenario::step("Hyper-C").unwrap_err();
    assert!(e.starts_with("`Hyper-C`: "), "{e}");
    assert!(Scenario::step("keys:").is_err());
}

#[test]
fn keyboard_setting_feature_and_switch_parsers() {
    assert_eq!(Scenario::keyboard("pc"), Ok(Keyboard::Pc));
    assert_eq!(
        Scenario::keyboard("ibm"),
        Ok(Keyboard::Type(cabbie_config::KbType::Ibm))
    );
    assert_eq!(
        Scenario::keyboard("mac"),
        Err("unknown keyboard type `mac`; expected apple, windows, ibm, chromebook or pc".into())
    );
    assert_eq!(
        Scenario::setting("multi_lang=true"),
        Ok((Setting::MultiLang, SettingValue::Bool(true)))
    );
    assert_eq!(
        Scenario::setting("pc_layout=position"),
        Ok((Setting::PcLayout, SettingValue::Choice("position")))
    );
    assert_eq!(
        Scenario::setting("multi_lang"),
        Err("`--setting multi_lang`: expected name=value".into())
    );
    assert_eq!(
        Scenario::setting("bogus=1"),
        Err("unknown setting `bogus`".into())
    );
    assert_eq!(
        Scenario::setting("multi_lang=yes"),
        Err("`yes` is not a value of `multi_lang`; expected true or false".into())
    );
    assert_eq!(
        Scenario::setting("pc_layout=x"),
        Err("`x` is not a value of `pc_layout`; expected label, position".into())
    );
    assert_eq!(
        Scenario::feature("browser_shortcuts=off"),
        Ok((Feature::BrowserShortcuts, false))
    );
    assert_eq!(
        Scenario::feature("browser_shortcuts=no"),
        Err("`--feature browser_shortcuts=no`: expected on or off".into())
    );
    assert_eq!(
        Scenario::feature("nope=on"),
        Err("unknown feature `nope`".into())
    );
    assert_eq!(Scenario::state_entry("dk=´"), Ok(("dk".into(), "´".into())));
    assert_eq!(Scenario::switch("--numlock", "on"), Ok(true));
    assert_eq!(
        Scenario::switch("--numlock", "1"),
        Err("`--numlock 1`: expected on or off".into())
    );
}

#[test]
fn run_refuses_unknown_or_mistyped_state() {
    let cfg = config(&[("settings.toml", "[state.flag]\ndefault = true\n")]);
    let mut s = Scenario::new("x");
    s.state.push(("nope".into(), "true".into()));
    assert_eq!(
        probe::run(&cfg, &s).unwrap_err(),
        "unknown state variable `nope`"
    );
    s.state[0] = ("flag".into(), "maybe".into());
    assert_eq!(
        probe::run(&cfg, &s).unwrap_err(),
        "`flag` takes true or false, not `maybe`"
    );
}

/// `rename` resets on an app change, and the probe's first focus is one:
/// a preset value must still be what the first step sees (R-X-E-1).
#[test]
fn run_applies_state_after_the_initial_focus() {
    let cfg = config(&[
        (
            "settings.toml",
            "[state.rename]\ndefault = true\nreset = \"app_change\"\n\
             [state.mode]\ndefault = \"a\"\nreset = \"app_change\"\n",
        ),
        (
            "keymaps/t.toml",
            &keymap("armed", "{ state = { rename = true } }", "ENTER = \"F2\""),
        ),
        (
            "keymaps/u.toml",
            &keymap(
                "b",
                "{ state = { mode = \"b\" } }",
                "\"Cmd-Left\" = \"Home\"",
            ),
        ),
    ]);
    let r = probe_with(&cfg, "org.gnome.Nautilus", &["Enter", "Cmd-Left"], |s| {
        s.state.push(("rename".into(), "false".into()));
        s.state.push(("mode".into(), "b".into()));
    });
    assert_eq!(outputs(&r), [["ENTER"], ["HOME"]]);
    assert_eq!(
        r.state,
        [
            ("mode".to_owned(), StateValue::Str("b".into())),
            ("rename".to_owned(), StateValue::Bool(false))
        ]
    );
    let r = probe(&cfg, "org.gnome.Nautilus", &["Enter"]);
    assert_eq!(outputs(&r), [["F2"]], "armed by default");
}

#[test]
fn run_with_no_steps_reports_only_the_context() {
    let cfg = config(&[("groups.toml", GROUPS)]);
    let mut s = Scenario::new("kitty");
    s.keyboard = Keyboard::Pc;
    let r = probe::run(&cfg, &s).unwrap();
    assert_eq!(
        r.to_string(),
        format!("{HEADER}\ncontext: terminal\nkbtype: apple\n")
    );
}

/// The example in docs/cabbie-test.md, byte for byte.
#[test]
fn the_documented_example() {
    let cfg = config(&[
        ("groups.toml", GROUPS),
        ("settings.toml", "[state.deadkey]\ndefault = \"\"\n"),
        (
            "modmaps/10-caps.toml",
            "[[modmap]]\nname = \"Caps\"\n[modmap.map]\nCAPSLOCK = \"ESC\"\n",
        ),
        (
            "keymaps/20-terminals.toml",
            &keymap(
                "Terminals",
                "{ context = \"terminal\" }",
                "\"Cmd-C\" = \"Shift-Ctrl-C\"",
            ),
        ),
    ]);
    let r = probe(&cfg, "kitty", &["Cmd-C", "keys:CAPSLOCK"]);
    let doc = include_str!("../../../docs/cabbie-test.md");
    let example = doc
        .split("## Report format\n\n```\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the doc has the example");
    assert_eq!(r.to_string(), example);
}

#[test]
fn a_physical_step_shows_modifier_suspend_and_a_combo_does_not() {
    // docs/cabbie-test.md: with the default 0 ms suspend timeout, a
    // `keys:` step shows the role's lone tap before the remap.
    let rows = "\"Cmd-Left\" = \"Home\"";
    let cfg = config(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let r = probe(
        &cfg,
        "org.gnome.Calculator",
        &["keys:LEFTMETA+LEFT", "Cmd-Left"],
    );
    assert_eq!(outputs(&r), [vec!["LEFTCTRL", "HOME"], vec!["HOME"]]);
}

#[test]
fn taps_are_spaced_by_min_tap_delay_so_each_counts() {
    let settings = "[timeouts]\nmin_tap_delay_ms = 500\ntap_interval_ms = 1500\n";
    let rows = "\"Cmd-Q\" = { multitap = [\"F1\", \"F2\", \"F3\"] }";
    let cfg = config(&[
        ("settings.toml", settings),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let r = probe_with(&cfg, "org.gnome.Calculator", &["Cmd-Q"], |s| s.taps = 3);
    assert_eq!(outputs(&r), [["F3"]]);
}

#[test]
fn fixed_keys_show_as_their_effects() {
    let cfg = config(&[]);
    let r = probe(&cfg, "org.gnome.Calculator", &["keys:F15", "keys:F16"]);
    assert_eq!(outputs(&r), [["diagnostics_dump"], ["emergency_disable"]]);
}

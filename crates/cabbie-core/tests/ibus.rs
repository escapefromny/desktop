//! IBus not running (keys.md, Errors and edge cases): an action that
//! would type through IBus Unicode entry is skipped, and its key falls
//! through to the role defaults, so Option plus the key goes out as Alt
//! plus the key. Everything else is unchanged, and Unicode entry comes
//! back once IBus runs again.

mod common;

use cabbie_config::StateValue;
use common::*;

const APP: &str = "org.gnome.Calculator";
const DK: &str = "[state.dk]\ndefault = \"\"\n[state.flag]\ndefault = true\n";
const E_ACUTE: [&str; 4] = ["Ctrl-Shift-U", "E", "9", "SPACE"];
/// A skipped `unicode` action: the effect the daemon warns on, then Alt
/// plus the key through the role defaults.
const SKIPPED: [&str; 2] = ["unicode_skipped", "Alt-E"];

/// A rig on a suspended config with `rows` in one keymap and `DK` states,
/// focused on `APP`, with IBus running or not.
fn rig(rows: &str, ibus: bool) -> Rig {
    let cfg = config_suspended(&[
        ("settings.toml", DK),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.engine.set_ibus_running(ibus);
    rig.focus(APP);
    rig
}

/// Option (Left Alt on an Apple keyboard) plus `key`, tapped.
fn option(rig: &mut Rig, key: &str) -> Vec<String> {
    rig.down(KBD, "LEFTALT").tap(key).up(KBD, "LEFTALT");
    let out = rig.take();
    rig.assert_nothing_down();
    out
}

#[test]
fn ibus_is_assumed_running_until_told_otherwise() {
    let cfg = config(&[]);
    assert!(Rig::new(&cfg).engine.ibus_running());
    let mut rig = rig("\"Option-E\" = { unicode = \"é\" }", true);
    assert!(rig.engine.ibus_running());
    assert_eq!(option(&mut rig, "E"), E_ACUTE);
}

#[test]
fn without_ibus_option_falls_through_to_alt_plus_the_key() {
    let mut rig = rig("\"Option-E\" = { unicode = \"é\" }", false);
    assert!(!rig.engine.ibus_running());
    assert_eq!(option(&mut rig, "E"), SKIPPED);
}

#[test]
fn the_fall_through_is_the_role_defaults_key_events() {
    let mut rig = rig("\"Option-E\" = { unicode = \"é\" }", false);
    rig.down(KBD, "LEFTALT").down(KBD, "E");
    // Through the role defaults, not typed: passthrough, and E stays down
    // while its input key is held.
    assert_eq!(rig.take_ev(), ["UnicodeSkipped", "+LEFTALT", "+E"]);
    rig.up(KBD, "E").up(KBD, "LEFTALT");
    assert_eq!(rig.take_ev(), ["-E", "-LEFTALT"]);
    rig.assert_nothing_down();
}

#[test]
fn a_sequence_with_unicode_in_it_is_skipped_whole() {
    // A dead key: typed, selected, remembered. Without IBus none of it
    // happens, so no character is selected and no state is armed.
    let rows =
        "\"Option-E\" = [{ unicode = \"´\" }, \"Shift-Left\", { set = \"dk\", value = \"´\" }]";
    let mut rig = rig(rows, false);
    assert_eq!(option(&mut rig, "E"), SKIPPED);
    // `dk` sorts and is declared first.
    assert_eq!(rig.engine.state()[0], StateValue::Str("".into()));
}

#[test]
fn unicode_nested_in_a_sequence_is_found() {
    let rows = "\"Option-E\" = [\"F1\", [\"F2\", { unicode = \"é\" }]]";
    let mut rig = rig(rows, false);
    assert_eq!(option(&mut rig, "E"), SKIPPED);
}

#[test]
fn a_latch_falls_through_only_on_the_branch_that_types_unicode() {
    let rows = "\"Option-E\" = { latch = \"flag\", on = { unicode = \"é\" }, off = \"F2\", then = \"toggle\" }";
    let mut rig = rig(rows, false);
    // flag is on: that branch types Unicode, so it falls through, and the
    // skipped action does not toggle.
    assert_eq!(option(&mut rig, "E"), SKIPPED);
    assert_eq!(option(&mut rig, "E"), SKIPPED);
    rig.engine.set_ibus_running(true);
    assert_eq!(option(&mut rig, "E"), E_ACUTE);
    // Now off: F2 needs no IBus.
    rig.engine.set_ibus_running(false);
    assert_eq!(option(&mut rig, "E"), ["F2"]);
}

#[test]
fn a_multitap_falls_through_for_the_count_that_types_unicode() {
    let settings = format!("{DK}[timeouts]\ntap_interval_ms = 200\n");
    let rows = "\"Option-E\" = { multitap = [{ unicode = \"é\" }, \"F2\"] }";
    let cfg = config_suspended(&[
        ("settings.toml", &settings),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.engine.set_ibus_running(false);
    rig.focus(APP);
    rig.down(KBD, "LEFTALT").tap("E").wait(200);
    rig.up(KBD, "LEFTALT");
    assert_eq!(rig.take(), SKIPPED);
    rig.assert_nothing_down();
    rig.down(KBD, "LEFTALT").tap("E").advance(70).tap("E");
    rig.up(KBD, "LEFTALT");
    assert_eq!(rig.take(), ["F2"]);
    rig.assert_nothing_down();
}

#[test]
fn actions_that_need_no_ibus_are_unchanged() {
    let rows = [
        "\"Option-A\" = { text = \"a\" }",
        "\"Option-B\" = \"Ctrl-B\"",
        "\"Option-C\" = \"ignore\"",
        "\"Option-D\" = [\"F1\", \"F2\"]",
    ]
    .join("\n");
    let mut rig = rig(&rows, false);
    assert_eq!(option(&mut rig, "A"), ["A"]);
    assert_eq!(option(&mut rig, "B"), ["Ctrl-B"]);
    assert!(option(&mut rig, "C").is_empty());
    assert_eq!(option(&mut rig, "D"), ["F1", "F2"]);
    // A key with no keymap goes out through the defaults as before.
    assert_eq!(option(&mut rig, "F"), ["Alt-F"]);
}

#[test]
fn unicode_entry_comes_back_when_ibus_runs_again() {
    let mut rig = rig("\"Option-E\" = { unicode = \"é\" }", true);
    assert_eq!(option(&mut rig, "E"), E_ACUTE);
    rig.engine.set_ibus_running(false);
    assert_eq!(option(&mut rig, "E"), SKIPPED);
    rig.engine.set_ibus_running(true);
    assert_eq!(option(&mut rig, "E"), E_ACUTE);
}

#[test]
fn a_reload_keeps_what_the_engine_knows_about_ibus() {
    let mut rig = rig("\"Option-E\" = { unicode = \"é\" }", false);
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Option-E\" = { unicode = \"è\" }"),
    )]);
    rig.engine.set_config(cfg);
    assert!(!rig.engine.ibus_running());
    assert_eq!(option(&mut rig, "E"), SKIPPED);
}

#[test]
fn unicode_a_sequence_selects_only_midway_is_skipped_not_passed() {
    // The sequence types no Unicode in the state it starts in, so it runs.
    // Its `set` then turns the latch to its Unicode branch: that element
    // is skipped like `ignore`, not passed, since a pass inside a sequence
    // would leave the key down past the chord that follows
    // (config-extensions.md, R-R1-A-4).
    let rows = "\"Option-E\" = [{ set = \"flag\", value = false }, { latch = \"flag\", on = \"F1\", off = { unicode = \"é\" }, then = \"keep\" }, \"Ctrl-B\"]";
    let mut rig = rig(rows, false);
    rig.down(KBD, "LEFTALT").down(KBD, "E");
    let ev = rig.take_ev();
    assert!(!ev.contains(&"+E".to_owned()), "E did not pass: {ev:?}");
    assert_eq!(
        ev.iter().filter(|e| *e == "UnicodeSkipped").count(),
        1,
        "the skipped element is reported: {ev:?}"
    );
    assert_eq!(
        rig.down_now(),
        Vec::<String>::new(),
        "nothing leaks: {ev:?}"
    );
    rig.up(KBD, "E").up(KBD, "LEFTALT");
    rig.take_ev();
    rig.assert_nothing_down();
    // The flag stays as the sequence set it.
    assert_eq!(rig.engine.state()[1], StateValue::Bool(false));
}

#[test]
fn unicode_a_sequence_selects_only_midway_still_types_with_ibus() {
    let rows = "\"Option-E\" = [{ set = \"flag\", value = false }, { latch = \"flag\", on = \"F1\", off = { unicode = \"é\" }, then = \"keep\" }, \"Ctrl-B\"]";
    let mut rig = rig(rows, true);
    let mut want = E_ACUTE.to_vec();
    want.push("Ctrl-B");
    assert_eq!(option(&mut rig, "E"), want);
}

#[test]
fn nothing_is_reported_when_nothing_is_skipped() {
    let mut rig = rig(
        "\"Option-E\" = { unicode = \"é\" }\n\"Option-B\" = \"Ctrl-B\"",
        true,
    );
    assert_eq!(option(&mut rig, "E"), E_ACUTE);
    rig.engine.set_ibus_running(false);
    // Rows that need no IBus report no skip.
    assert_eq!(option(&mut rig, "B"), ["Ctrl-B"]);
    assert_eq!(option(&mut rig, "F"), ["Alt-F"]);
    // Every skipped action is reported, not only the first: the daemon
    // decides how often to tell the user.
    assert_eq!(option(&mut rig, "E"), SKIPPED);
    assert_eq!(option(&mut rig, "E"), SKIPPED);
}

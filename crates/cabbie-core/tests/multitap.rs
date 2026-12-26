//! Multitap selection on a manual clock: by count, by another key, by
//! `tap_interval`, and by flush.

mod common;

use std::time::Duration;

use cabbie_config::Action;
use cabbie_core::multitap_action;
use common::*;

const APP: &str = "org.gnome.Calculator";

fn tapper() -> Rig {
    let settings = "[timeouts]\ntap_interval_ms = 200\n";
    let rows = "\"Cmd-Q\" = { multitap = [\"F1\", \"F2\", \"F3\"] }";
    let cfg = config_suspended(&[
        ("settings.toml", settings),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA");
    rig
}

/// The default `min_tap_delay`: the least gap that counts as a new tap.
const MIN_TAP_DELAY: u64 = 70;

#[test]
fn reaching_the_last_action_fires_at_once() {
    let mut rig = tapper();
    rig.tap("Q").advance(MIN_TAP_DELAY).tap("Q");
    assert!(rig.take().is_empty(), "waiting for a third tap");
    rig.advance(MIN_TAP_DELAY).tap("Q");
    assert_eq!(rig.take(), ["F3"]);
    assert_eq!(rig.engine.next_deadline(), None);
}

#[test]
fn the_interval_passing_fires_the_count() {
    let mut rig = tapper();
    rig.tap("Q").advance(150).tap("Q");
    let deadline = rig.engine.next_deadline().expect("pending");
    assert_eq!(deadline - rig.engine.now(), Duration::from_millis(200));
    rig.advance(199);
    rig.engine.tick(&mut rig.out);
    assert!(rig.take().is_empty());
    rig.advance(1);
    rig.engine.tick(&mut rig.out);
    assert_eq!(rig.take(), ["F2"]);
    rig.up(KBD, "LEFTMETA");
    rig.assert_nothing_down();
}

#[test]
fn another_key_fires_the_count_then_goes_on() {
    let mut rig = tapper();
    rig.tap("Q").tap("W");
    assert_eq!(rig.take(), ["F1", "Ctrl-W"]);
}

#[test]
fn flush_fires_what_is_pending() {
    let mut rig = tapper();
    rig.tap("Q");
    rig.engine.flush(&mut rig.out);
    assert_eq!(rig.take(), ["F1"]);
    rig.engine.flush(&mut rig.out);
    assert!(rig.take().is_empty());
}

#[test]
fn a_multitap_of_pass_goes_out_through_defaults() {
    let rows = "\"Cmd-Q\" = { multitap = [\"pass\", \"F2\"] }";
    let cfg = config(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let r = probe(&cfg, APP, &["Cmd-Q"]);
    assert_eq!(outputs(&r), [["Ctrl-Q"]]);
}

#[test]
fn a_scenario_taps_each_step_several_times() {
    let rows = "\"Cmd-Q\" = { multitap = [\"F1\", \"F2\", \"F3\"] }";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let r = probe_with(&cfg, APP, &["Cmd-Q", "keys:LEFTMETA+Q"], |s| s.taps = 2);
    assert_eq!(outputs(&r), [["F2"], ["F2"]]);
    let shown = r.to_string();
    assert!(
        shown.contains("  multitap: keymaps/t.toml:1:1 \"t\": \"Cmd-Q\" taps 2 = \"F2\"\n"),
        "{shown}"
    );
}

#[test]
fn multitap_action_clamps_the_count() {
    let actions = [Action::Ignore, Action::Pass];
    assert_eq!(multitap_action(&actions, 0), &Action::Ignore);
    assert_eq!(multitap_action(&actions, 1), &Action::Ignore);
    assert_eq!(multitap_action(&actions, 2), &Action::Pass);
    assert_eq!(multitap_action(&actions, 9), &Action::Pass);
}

#[test]
fn removing_the_device_drops_its_pending_multitap() {
    let mut rig = tapper();
    rig.tap("Q");
    rig.engine.remove_device(KBD, &mut rig.out);
    assert!(rig.take().is_empty());
    assert_eq!(rig.engine.next_deadline(), None);
}

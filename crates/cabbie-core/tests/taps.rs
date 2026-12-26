//! Tap timing on a manual clock: multitap counts against `tap_interval`
//! and `min_tap_delay`, and tap-and-hold (multipurpose) keys against
//! their `multipurpose` timeout, globally and per app.

mod common;

use std::time::Duration;

use common::*;

const APP: &str = "org.gnome.Calculator";

/// Cmd held on a 200 ms tap interval and a 70 ms min tap delay.
fn tapper(settings: &str) -> Rig {
    let rows = "\"Cmd-Q\" = { multitap = [\"F1\", \"F2\", \"F3\"] }";
    let cfg = config_suspended(&[
        ("settings.toml", settings),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA");
    rig
}

const TIMES: &str = "[timeouts]\ntap_interval_ms = 200\nmin_tap_delay_ms = 70\n";

#[test]
fn multitap_counts_one_two_and_three() {
    for (taps, expected) in [(1, "F1"), (2, "F2"), (3, "F3")] {
        let mut rig = tapper(TIMES);
        for n in 0..taps {
            if n > 0 {
                rig.advance(100);
            }
            rig.tap("Q");
        }
        rig.wait(200);
        assert_eq!(rig.take(), [expected], "{taps} taps");
        rig.up(KBD, "LEFTMETA");
        rig.assert_nothing_down();
    }
}

#[test]
fn a_tap_sooner_than_min_tap_delay_does_not_count() {
    let mut rig = tapper(TIMES);
    rig.tap("Q").advance(69).tap("Q");
    rig.wait(200);
    assert_eq!(rig.take(), ["F1"], "the bounce was ignored");
}

#[test]
fn a_tap_exactly_min_tap_delay_later_counts() {
    let mut rig = tapper(TIMES);
    rig.tap("Q").advance(70).tap("Q");
    rig.wait(200);
    assert_eq!(rig.take(), ["F2"]);
}

#[test]
fn an_ignored_tap_does_not_extend_the_interval() {
    let mut rig = tapper(TIMES);
    rig.tap("Q");
    let first = rig.engine.now();
    rig.advance(50).tap("Q");
    assert_eq!(
        rig.engine.next_deadline(),
        Some(first + Duration::from_millis(200)),
        "still measured from the counted tap"
    );
}

#[test]
fn the_interval_is_measured_from_the_last_counted_tap() {
    let mut rig = tapper(TIMES);
    rig.tap("Q").advance(190).tap("Q");
    let second = rig.engine.now();
    assert_eq!(
        rig.engine.next_deadline(),
        Some(second + Duration::from_millis(200))
    );
    rig.wait(199);
    assert!(rig.take().is_empty());
    rig.wait(1);
    assert_eq!(rig.take(), ["F2"]);
}

#[test]
fn a_tap_after_the_interval_starts_over() {
    let mut rig = tapper(TIMES);
    rig.tap("Q").wait(200).tap("Q").wait(200);
    assert_eq!(rig.take(), ["F1", "F1"]);
}

#[test]
fn the_tap_timeouts_can_be_set_per_app() {
    let over = "[[timeouts.override]]\nwhen = { app = \"slow\" }\ntap_interval_ms = 500\n";
    let settings = format!("{TIMES}{over}");
    let mut rig = tapper(&settings);
    rig.focus("slow").down(KBD, "LEFTMETA");
    rig.tap("Q").advance(400).tap("Q").wait(499);
    assert!(rig.take().is_empty());
    rig.wait(1);
    assert_eq!(rig.take(), ["F2"]);
}

fn caps(settings: &str) -> Rig {
    let mp = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = { tap = \"ESC\", hold = \"LEFTSHIFT\" }\n";
    let cfg = config(&[("settings.toml", settings), ("modmaps/m.toml", mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig
}

#[test]
fn multipurpose_tap_released_before_the_timeout() {
    let mut rig = caps("");
    rig.down(KBD, "CAPSLOCK").wait(999).up(KBD, "CAPSLOCK");
    assert_eq!(rig.take(), ["ESC"]);
    rig.assert_nothing_down();
}

#[test]
fn multipurpose_hold_at_the_default_one_second_timeout() {
    let mut rig = caps("");
    rig.down(KBD, "CAPSLOCK");
    assert_eq!(
        rig.engine.next_deadline(),
        Some(rig.engine.now() + Duration::from_secs(1))
    );
    rig.wait(1000);
    assert_eq!(
        rig.take_ev(),
        ["+LEFTSHIFT"],
        "a Shift role, emitted at once"
    );
    rig.tap("A").up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["+A", "-A", "-LEFTSHIFT"], "Shift-A");
    rig.assert_nothing_down();
}

#[test]
fn multipurpose_hold_when_another_key_goes_down_first() {
    let mut rig = caps("");
    rig.down(KBD, "CAPSLOCK")
        .advance(10)
        .tap("A")
        .up(KBD, "CAPSLOCK");
    assert_eq!(rig.take(), ["Shift-A"]);
    assert_eq!(rig.engine.next_deadline(), None);
}

#[test]
fn multipurpose_repeats_are_dropped_until_it_resolves() {
    let mut rig = caps("");
    rig.down(KBD, "CAPSLOCK").repeat(KBD, "CAPSLOCK");
    assert!(rig.take_ev().is_empty());
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take(), ["ESC"]);
}

#[test]
fn the_multipurpose_timeout_can_be_set_per_app() {
    let over = "[[timeouts.override]]\nwhen = { app = \"quick\" }\nmultipurpose_ms = 200\n";
    let mut rig = caps(over);
    rig.focus("quick").down(KBD, "CAPSLOCK").wait(199);
    assert!(rig.take_ev().is_empty());
    rig.wait(1);
    assert_eq!(rig.take_ev(), ["+LEFTSHIFT"]);
    rig.up(KBD, "CAPSLOCK");
    rig.focus(APP).down(KBD, "CAPSLOCK").wait(200);
    assert!(rig.take_ev().iter().all(|e| e != "+LEFTSHIFT"), "1 s here");
}

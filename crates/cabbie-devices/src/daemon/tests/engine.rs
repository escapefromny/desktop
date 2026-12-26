//! The daemon and the engine: devices, pointer activity, releases and
//! pacing by the engine's throttle.

use super::*;
use crate::fixtures::*;

fn adds(ops: &[Op]) -> Vec<(DeviceId, DeviceInfo)> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Add(id, info) => Some((*id, info.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_keypad_excluded_keyboard_reaches_the_engine_excluded() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard()), ("event9", combo_receiver())],
        settings: "[devices]\nkeypad_exclude = [\"Wireless Combo Receiver\"]\n",
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    let excluded: Vec<(DeviceId, bool)> = adds(&rig.take())
        .into_iter()
        .map(|(id, info)| (id, info.keypad_excluded))
        .collect();
    assert_eq!(
        excluded,
        [(rig.id("event4"), false), (rig.id("event9"), true)]
    );
    let r = rig.daemon.records().iter().find(|r| r.event == "event9");
    assert!(r.unwrap().keypad_excluded);
}

#[test]
fn keypad_exclusion_survives_disable_and_enable() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event9", combo_receiver())],
        settings: "[devices]\nkeypad_exclude = [\"Wireless Combo Receiver\"]\n",
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.control(Control::SetEnabled(false));
    rig.take();
    rig.control(Control::SetEnabled(true));
    let added = adds(&rig.take());
    assert_eq!(added.len(), 1);
    assert!(added[0].1.keypad_excluded);
}

#[test]
fn synthetic_output_is_paced_by_the_throttle() {
    let mut rig = desk();
    rig.daemon.engine_mut().synthetic = true;
    rig.msg(k(rig.id("event4"), "B", 1));
    let b = key("B").code();
    assert_eq!(
        rig.take(),
        [
            Op::Sleep(Duration::from_millis(9)),
            Op::Key(b, 1),
            Op::Sleep(Duration::from_millis(13))
        ]
    );
}

#[test]
fn a_configured_throttle_is_used() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        settings: "[throttle]\npre_ms = 0\npost_ms = 30\n",
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.daemon.engine_mut().synthetic = true;
    rig.take();
    rig.msg(k(rig.id("event4"), "B", 1));
    let ops = rig.take();
    assert_eq!(ops[0], Op::Sleep(cabbie_core::pacing::MIN_GAP));
    assert_eq!(ops[2], Op::Sleep(Duration::from_millis(31)));
}

#[test]
fn the_throttle_is_read_from_the_engine_at_each_write() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.daemon.engine_mut().synthetic = true;
    let kb = rig.id("event4");
    rig.take();
    rig.msg(k(kb, "B", 1));
    assert_eq!(rig.take()[0], Op::Sleep(Duration::from_millis(9)));
    // A reload changes the engine's throttle; the next write follows it.
    rig.daemon.engine_mut().throttle = zero_throttle();
    rig.msg(k(kb, "B", 0));
    let b = key("B").code();
    let min = cabbie_core::pacing::MIN_GAP;
    assert_eq!(rig.take(), [Op::Sleep(min), Op::Key(b, 0), Op::Sleep(min)]);
}

fn desk() -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices: vec![
            ("event4", magic_keyboard()),
            ("event5", mouse()),
            ("event9", combo_receiver()),
        ],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

#[test]
fn pointer_activity_is_fed_only_from_a_watched_pointer_while_enabled() {
    let mut rig = desk();
    let (mouse, kb) = (rig.id("event5"), rig.id("event4"));
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    assert_eq!(rig.take(), [Op::Activity(Motion)]);
    // A keyboard is not watched, and an unknown id is a stale reader.
    rig.msg(DeviceMsg::Activity {
        dev: kb,
        kind: Motion,
    });
    rig.msg(DeviceMsg::Activity {
        dev: DeviceId(999),
        kind: Motion,
    });
    assert_eq!(rig.take(), []);
    rig.control(Control::SetEnabled(false));
    rig.take();
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    assert_eq!(rig.take(), []);
    rig.control(Control::SetEnabled(true));
    rig.take();
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    assert_eq!(rig.take(), [Op::Activity(Motion)]);
}

/// The position of the first op matching `f`.
fn at(ops: &[Op], f: impl Fn(&Op) -> bool) -> usize {
    ops.iter()
        .position(f)
        .unwrap_or_else(|| panic!("not found in {ops:?}"))
}

#[test]
fn disabling_has_the_engine_release_everything_before_letting_go() {
    let mut rig = desk();
    let (kb, combo) = (rig.id("event4"), rig.id("event9"));
    rig.msg(k(kb, "A", 1));
    rig.msg(k(combo, "B", 1));
    rig.take();
    rig.control(Control::SetEnabled(false));
    let ops = rig.take();
    let release = at(&ops, |o| *o == Op::EngineReleaseAll);
    let a_up = at(&ops, |o| *o == Op::Key(key("A").code(), 0));
    let b_up = at(&ops, |o| *o == Op::Key(key("B").code(), 0));
    let first_close = at(&ops, |o| matches!(o, Op::Close(_)));
    assert!(release < a_up && release < b_up, "{ops:?}");
    assert!(a_up < first_close && b_up < first_close, "{ops:?}");
    assert!(ops.contains(&Op::Close(kb)) && ops.contains(&Op::Close(combo)));
}

#[test]
fn shutdown_has_the_engine_release_everything_before_letting_go() {
    let mut rig = desk();
    let kb = rig.id("event4");
    rig.msg(k(kb, "A", 1));
    rig.take();
    assert_eq!(rig.control(Control::Shutdown("t".into())), Some("t".into()));
    rig.daemon.shutdown();
    let ops = rig.take();
    let release = at(&ops, |o| *o == Op::EngineReleaseAll);
    let a_up = at(&ops, |o| *o == Op::Key(key("A").code(), 0));
    assert!(release < a_up && a_up < at(&ops, |o| matches!(o, Op::Close(_))));
    assert_eq!(ops.last(), Some(&Op::ReleaseAll), "the sink backstop");
}

#[test]
fn shutdown_while_disabled_still_releases() {
    let mut rig = desk();
    rig.control(Control::SetEnabled(false));
    rig.take();
    assert_eq!(rig.control(Control::Shutdown("t".into())), Some("t".into()));
    rig.daemon.shutdown();
    let ops = rig.take();
    assert!(ops.contains(&Op::EngineReleaseAll), "{ops:?}");
    assert_eq!(ops.last(), Some(&Op::ReleaseAll));
}

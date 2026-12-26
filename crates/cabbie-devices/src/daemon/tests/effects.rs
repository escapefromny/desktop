//! Engine effects and the daemon's own effects.

use super::*;
use crate::fixtures::*;
use cabbie_config::Builtin;

fn rig() -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard()), ("event5", mouse())],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

fn effect(rig: &mut Rig, e: Effect) {
    rig.control(Control::Run(Box::new(
        move |_: &mut FakeEngine, out: &mut Vec<OutEvent>| {
            out.push(OutEvent::Effect(e));
        },
    )));
}

#[test]
fn the_emergency_release_disables() {
    let mut rig = rig();
    let kb = rig.id("event4");
    rig.msg(k(kb, "LEFTCTRL", 1));
    rig.msg(k(kb, "F16", 1));
    assert!(!rig.daemon.is_enabled());
    let ops = rig.take();
    assert!(ops.contains(&Op::Key(key("LEFTCTRL").code(), 0)), "{ops:?}");
    assert!(ops.contains(&Op::Close(kb)));
    assert_eq!(rig.state("event4"), Some(DeviceState::Disabled));
    assert_eq!(rig.state("event5"), Some(DeviceState::Watched));
    // Only SetEnabled(true) brings it back.
    rig.control(Control::SetEnabled(true));
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn the_diagnostics_dump_changes_nothing() {
    let mut rig = rig();
    let kb = rig.id("event4");
    rig.msg(k(kb, "F15", 1));
    rig.msg(k(kb, "F15", 0));
    rig.control(Control::DumpDiagnostics);
    assert!(rig.daemon.is_enabled());
    assert_eq!(rig.take(), []);
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn the_engines_emergency_disable_goes_to_the_daemon_not_the_handler() {
    let mut rig = rig();
    let kb = rig.id("event4");
    rig.control(Control::Run(Box::new(
        |_: &mut FakeEngine, out: &mut Vec<OutEvent>| {
            out.push(OutEvent::Key {
                key: Key::ESC,
                value: KeyValue::Release,
                source: Source::Passthrough,
            });
            out.push(OutEvent::Effect(Effect::EmergencyDisable));
        },
    )));
    assert!(!rig.daemon.is_enabled());
    let ops = rig.take();
    // The engine's releases go out before anything is let go of.
    assert_eq!(ops[0], Op::Key(Key::ESC.code(), 0));
    assert!(ops.contains(&Op::Close(kb)), "{ops:?}");
    assert!(!ops.iter().any(|o| matches!(o, Op::Effect(..))), "{ops:?}");
}

#[test]
fn an_emergency_disable_while_disabled_changes_nothing() {
    let mut rig = rig();
    rig.control(Control::SetEnabled(false));
    rig.take();
    effect(&mut rig, Effect::EmergencyDisable);
    assert!(!rig.daemon.is_enabled());
    assert_eq!(rig.take(), []);
    rig.control(Control::SetEnabled(true));
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn the_engines_diagnostics_dump_goes_to_the_daemon_not_the_handler() {
    let mut rig = rig();
    effect(&mut rig, Effect::DiagnosticsDump);
    assert!(rig.daemon.is_enabled());
    assert_eq!(rig.take(), []);
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn toggle_enabled_twice_enables_again() {
    let mut rig = rig();
    effect(&mut rig, Effect::Builtin(Builtin::ToggleEnabled));
    effect(&mut rig, Effect::Builtin(Builtin::ToggleEnabled));
    assert!(rig.daemon.is_enabled());
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    assert!(!rig.take().iter().any(|o| matches!(o, Op::Effect(..))));
}

#[test]
fn toggle_enabled_disables() {
    let mut rig = rig();
    effect(&mut rig, Effect::Builtin(Builtin::ToggleEnabled));
    assert!(!rig.daemon.is_enabled());
    assert!(rig.take().contains(&Op::Close(rig.id("event4"))));
}

#[test]
fn other_effects_go_to_the_handler_with_the_context() {
    let mut rig = rig();
    for e in [
        Effect::Exec(vec!["true".into()]),
        Effect::Notify("hello".into()),
        Effect::Builtin(Builtin::Diagnostics),
        Effect::Builtin(Builtin::LogContext),
    ] {
        effect(&mut rig, e.clone());
        assert_eq!(rig.take(), [Op::Effect(e, "fake context".into())]);
    }
}

#[test]
fn effects_keep_their_place_among_keys() {
    let mut rig = rig();
    rig.control(Control::Run(Box::new(
        |_: &mut FakeEngine, out: &mut Vec<OutEvent>| {
            let key = |value| OutEvent::Key {
                key: Key::ESC,
                value,
                source: Source::Passthrough,
            };
            out.push(key(KeyValue::Press));
            out.push(OutEvent::Effect(Effect::Notify("n".into())));
            out.push(OutEvent::Sleep(Duration::from_millis(5)));
            out.push(key(KeyValue::Release));
        },
    )));
    let esc = Key::ESC.code();
    assert_eq!(
        rig.take(),
        [
            Op::Key(esc, 1),
            Op::Effect(Effect::Notify("n".into()), "fake context".into()),
            Op::Sleep(Duration::from_millis(5)),
            Op::Key(esc, 0),
        ]
    );
}

#[test]
fn the_log_handler_runs_exec_and_survives_bad_commands() {
    let mut fx = LogEffects;
    let mut ctx = || "ctx".to_owned();
    fx.run(Effect::Exec(vec!["true".into()]), &mut ctx);
    fx.run(Effect::Exec(vec![]), &mut ctx);
    fx.run(
        Effect::Exec(vec!["/nonexistent/cabbie-test-binary".into()]),
        &mut ctx,
    );
    fx.run(Effect::Notify("n".into()), &mut ctx);
    fx.run(Effect::UnicodeSkipped, &mut ctx);
    fx.run(Effect::Builtin(Builtin::LogContext), &mut ctx);
    fx.run(Effect::Builtin(Builtin::ToggleForcedNumpad), &mut ctx);
    // The daemon's own never reach a handler; if one did, it is ignored.
    fx.run(Effect::DiagnosticsDump, &mut ctx);
    fx.run(Effect::EmergencyDisable, &mut ctx);
}

#[test]
fn exec_runs_the_command_without_a_shell() {
    let dir = std::env::temp_dir().join(format!("cabbie-exec-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    spawn(&["mkdir".into(), dir.display().to_string()]);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !dir.is_dir() {
        assert!(Instant::now() < deadline, "mkdir never ran");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

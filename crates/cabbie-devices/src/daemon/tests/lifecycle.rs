//! Start, hotplug, EBUSY, permissions, enable and disable.

use super::*;
use crate::classify::Class;
use crate::fixtures::*;

pub(super) fn desk() -> RigOptions {
    RigOptions {
        devices: vec![
            ("event2", power_button()),
            ("event3", laptop_keyboard()),
            ("event4", magic_keyboard()),
            ("event5", mouse()),
            ("event9", combo_receiver()),
            ("event20", rustdesk()),
            ("event30", cabbie_keyboard("cabbie keyboard")),
        ],
        ..RigOptions::default()
    }
}

#[test]
fn start_grabs_keyboards_watches_pointers_and_leaves_the_rest() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let states: Vec<(&str, DeviceState)> = [
        "event2", "event3", "event4", "event5", "event9", "event20", "event30",
    ]
    .into_iter()
    .map(|e| (e, rig.state(e).unwrap()))
    .collect();
    use DeviceState::*;
    assert_eq!(
        states,
        [
            ("event2", Left),
            ("event3", Grabbed),
            ("event4", Grabbed),
            ("event5", Watched),
            ("event9", Grabbed),
            ("event20", Left),
            ("event30", Left),
        ]
    );
    let ops = rig.take();
    let opens: Vec<&Op> = ops.iter().filter(|o| matches!(o, Op::Open(..))).collect();
    assert_eq!(opens.len(), 4, "{ops:?}");
    assert!(ops.contains(&Op::Open(
        "event9".into(),
        rig.id("event9"),
        Kind::Keyboard {
            forward_pointer: true
        }
    )));
    assert!(ops.contains(&Op::Open("event5".into(), rig.id("event5"), Kind::Pointer)));
    // The engine learns each keyboard with its detected type.
    let adds: Vec<&Op> = ops.iter().filter(|o| matches!(o, Op::Add(..))).collect();
    assert_eq!(
        adds,
        [
            &Op::Add(
                rig.id("event3"),
                DeviceInfo {
                    name: "AT Translated Set 2 keyboard".into(),
                    detected: None,
                    keypad_excluded: false,
                }
            ),
            &Op::Add(
                rig.id("event4"),
                DeviceInfo {
                    name: "Apple Inc. Magic Keyboard".into(),
                    detected: Some(cabbie_config::KbType::Apple),
                    keypad_excluded: false,
                }
            ),
            &Op::Add(
                rig.id("event9"),
                DeviceInfo {
                    name: "Wireless Combo Receiver".into(),
                    detected: None,
                    keypad_excluded: false,
                }
            ),
        ]
    );
    let r = rig
        .daemon
        .records()
        .iter()
        .find(|r| r.event == "event3")
        .unwrap();
    assert_eq!(r.classified.class, Class::Keyboard);
    assert_eq!(r.kbtype.as_ref().unwrap().0, cabbie_config::KbType::Apple);
}

#[test]
fn ids_are_unique_and_never_reused() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let ids: Vec<u32> = rig.daemon.records().iter().map(|r| r.id.0).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7]);
    rig.unplug("event3");
    rig.msg(DeviceMsg::Removed {
        event: "event3".into(),
    });
    rig.plug("event3", laptop_keyboard());
    rig.msg(DeviceMsg::Appeared {
        event: "event3".into(),
    });
    assert_eq!(rig.id("event3"), DeviceId(8));
}

#[test]
fn no_keyboards_is_not_an_error() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event5", mouse()), ("event2", power_button())],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    assert!(
        rig.daemon
            .records()
            .iter()
            .all(|r| r.state != DeviceState::Grabbed)
    );
    // A keyboard plugged in later is grabbed.
    rig.plug("event4", magic_keyboard());
    rig.msg(DeviceMsg::Appeared {
        event: "event4".into(),
    });
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn missing_permission_at_start_is_fatal_and_names_the_fix() {
    let mut rig = Rig::new(desk());
    rig.outcome("event4", &[Outcome::Permission]);
    let e = rig.daemon.start().unwrap_err();
    assert!(
        matches!(&e, StartError::Permission { node, name } if node == "/dev/input/event4" && name == "Apple Inc. Magic Keyboard")
    );
    let text = e.to_string();
    assert!(text.contains("`input` group"), "{text}");
    assert!(
        text.contains("/etc/udev/rules.d/70-cabbie-input.rules"),
        "{text}"
    );
    assert!(text.contains("cabbie doctor"), "{text}");
}

#[test]
fn missing_permission_on_a_pointer_at_start_is_fatal_too() {
    let mut rig = Rig::new(desk());
    rig.outcome("event5", &[Outcome::Permission]);
    assert!(matches!(
        rig.daemon.start(),
        Err(StartError::Permission { .. })
    ));
}

#[test]
fn a_fresh_node_without_permission_is_retried() {
    let mut rig = Rig::new(RigOptions::default());
    rig.daemon.start().unwrap();
    assert_eq!(rig.daemon.deadline(), None);
    rig.plug("event4", magic_keyboard());
    rig.outcome("event4", &[Outcome::Permission, Outcome::Permission]);
    rig.msg(DeviceMsg::Appeared {
        event: "event4".into(),
    });
    let t0 = *rig.now.lock().unwrap();
    assert!(matches!(
        rig.state("event4"),
        Some(DeviceState::Waiting { attempts: 1, .. })
    ));
    assert_eq!(rig.daemon.deadline(), Some(t0 + RETRY_INTERVAL));
    // udev changing the node's mode is a cue to retry at once.
    rig.msg(DeviceMsg::Appeared {
        event: "event4".into(),
    });
    assert!(matches!(
        rig.state("event4"),
        Some(DeviceState::Waiting { attempts: 2, .. })
    ));
    // Not due yet: nothing happens.
    rig.daemon.timers();
    assert!(matches!(
        rig.state("event4"),
        Some(DeviceState::Waiting { attempts: 2, .. })
    ));
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    assert_eq!(rig.daemon.deadline(), None);
}

#[test]
fn a_node_that_never_becomes_readable_is_given_up() {
    let mut rig = Rig::new(RigOptions::default());
    rig.daemon.start().unwrap();
    rig.plug("event4", magic_keyboard());
    rig.outcome("event4", &vec![Outcome::Permission; MAX_ATTEMPTS as usize]);
    rig.msg(DeviceMsg::Appeared {
        event: "event4".into(),
    });
    for _ in 1..MAX_ATTEMPTS {
        rig.advance(RETRY_INTERVAL);
        rig.daemon.timers();
    }
    assert!(matches!(rig.state("event4"), Some(DeviceState::Failed(_))));
    assert_eq!(rig.daemon.deadline(), None);
    let opens = rig
        .take()
        .iter()
        .filter(|o| matches!(o, Op::Open(..)))
        .count();
    assert_eq!(opens, MAX_ATTEMPTS as usize);
}

#[test]
fn ebusy_is_logged_once_and_not_retried_until_replugged() {
    let mut rig = Rig::new(desk());
    rig.outcome("event4", &[Outcome::Busy]);
    rig.daemon.start().unwrap();
    assert_eq!(rig.state("event4"), Some(DeviceState::Busy));
    rig.take();
    // Attribute changes, a disable/enable cycle and timers do not retry it.
    rig.msg(DeviceMsg::Appeared {
        event: "event4".into(),
    });
    rig.control(Control::SetEnabled(false));
    rig.control(Control::SetEnabled(true));
    rig.advance(Duration::from_secs(10));
    rig.daemon.timers();
    assert!(
        !rig.take()
            .iter()
            .any(|o| matches!(o, Op::Open(e, ..) if e == "event4"))
    );
    assert_eq!(rig.state("event4"), Some(DeviceState::Busy));
    // Replugging it does.
    rig.msg(DeviceMsg::Removed {
        event: "event4".into(),
    });
    assert_eq!(rig.state("event4"), None);
    rig.msg(DeviceMsg::Appeared {
        event: "event4".into(),
    });
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn refused_and_vanished_devices_fail_without_stopping_start() {
    let mut rig = Rig::new(desk());
    rig.outcome("event3", &[Outcome::Refused]);
    rig.outcome("event4", &[Outcome::Gone]);
    rig.daemon.start().unwrap();
    assert!(matches!(rig.state("event3"), Some(DeviceState::Failed(_))));
    assert!(matches!(rig.state("event4"), Some(DeviceState::Failed(_))));
    assert_eq!(rig.state("event9"), Some(DeviceState::Grabbed));
}

#[test]
fn a_device_whose_sysfs_cannot_be_read_is_skipped() {
    let mut rig = Rig::new(RigOptions::default());
    rig.daemon.start().unwrap();
    rig.msg(DeviceMsg::Appeared {
        event: "event77".into(),
    });
    assert_eq!(rig.state("event77"), None);
}

#[test]
fn test_mode_never_opens_other_devices() {
    let prefix = crate::mode::TestPrefix::new("cabbie-test-d1").unwrap();
    let mut opts = desk();
    opts.mode = Mode::Test(prefix);
    opts.settings = "[devices]\ninclude = [\"cabbie-test-d1 kbd\"]\n";
    opts.devices
        .push(("event50", cabbie_keyboard("cabbie-test-d1 kbd")));
    opts.devices
        .push(("event51", cabbie_keyboard("cabbie-test-d1 output keyboard")));
    let mut rig = Rig::new(opts);
    rig.daemon.start().unwrap();
    let opens: Vec<String> = rig
        .take()
        .into_iter()
        .filter_map(|o| match o {
            Op::Open(e, ..) => Some(e),
            _ => None,
        })
        .collect();
    assert_eq!(opens, ["event50"]);
}

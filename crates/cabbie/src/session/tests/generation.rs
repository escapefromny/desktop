//! `keymap_generation` (C1-f): it moves, with one `StatusChanged`, on
//! every reload (good or failed), enable switch, feature or setting
//! change and kbtype change of the keyboard in use, starts above zero
//! with the detected desktop, and stays put while someone types.

use zbus::zvariant::Value;

use super::*;

fn rig() -> Rig {
    Rig::start(Options {
        files: vec![keymap("one", "{}", "\"Cmd-K\" = \"F9\"")],
        devices: kbd(),
        ..Options::default()
    })
}

fn generation(rig: &Rig) -> u64 {
    rig.status().engine.keymap_generation
}

/// Runs `action` and returns (how much the generation moved, how many
/// `StatusChanged` it caused).
fn moved(rig: &mut Rig, action: impl FnOnce(&Rig)) -> (u64, usize) {
    rig.settle();
    let before = generation(rig);
    let signals = rig.count(action);
    (generation(rig) - before, signals)
}

/// Waits until a reload has been applied: the generation has moved and
/// its `StatusChanged` arrived.
fn wait_for_reload(rig: &mut Rig, before: u64) {
    while generation(rig) == before {
        rig.signals.next();
    }
    rig.settle();
}

#[test]
fn it_starts_above_zero_with_the_detected_desktop() {
    let rig = Rig::start(Options {
        environment: cabbie_core::env::Environment {
            desktop: "gnome".into(),
            distro: "ubuntu".into(),
            desktop_version: Some(49),
        },
        ..Options::default()
    });
    assert!(generation(&rig) >= 1, "{}", generation(&rig));
}

#[test]
fn a_good_reload_moves_it_with_one_signal_even_when_status_is_otherwise_the_same() {
    let mut rig = rig();
    rig.settle();
    let before = generation(&rig);
    let dict = rig.dict();
    // Same keymap name, different mapping: nothing else in Status moves.
    let (rel, text) = keymap("one", "{}", "\"Cmd-K\" = \"F7\"");
    rig.dir.write(&format!("keys/{rel}"), &text);
    wait_for_reload(&mut rig, before);
    assert!(presses(&rig.cmd("K"), "F7"), "the reload applied");
    assert_eq!(generation(&rig), before + 1);
    let mut after = rig.dict();
    after.remove("keymap_generation");
    let mut dict = dict;
    dict.remove("keymap_generation");
    assert_eq!(after, dict, "only the generation tells the reload apart");
}

#[test]
fn a_failed_reload_moves_it_too() {
    let mut rig = rig();
    rig.settle();
    let before = generation(&rig);
    rig.dir.write("keys/settings.toml", "nope = 1\n");
    while rig.status().config_error.is_none() {
        rig.signals.next();
    }
    rig.settle();
    assert_eq!(generation(&rig), before + 1);
    assert!(presses(&rig.cmd("K"), "F9"), "the last good config stays");
    // Saving the same bad file again is another reload that failed.
    let again = generation(&rig);
    rig.dir
        .write("keys/settings.toml", &format!("{SETTINGS}nope = 1\n"));
    wait_for_reload(&mut rig, again);
    assert_eq!(generation(&rig), again + 1);
}

#[test]
fn enable_feature_and_setting_changes_move_it_once_with_one_signal() {
    let mut rig = rig();
    let mut check = |what: &str, call: &dyn Fn(&Rig)| {
        assert_eq!(moved(&mut rig, call), (1, 1), "{what}");
    };
    check("SetEnabled false", &|r| {
        r.call("SetEnabled", &(false,)).unwrap();
    });
    check("SetEnabled true", &|r| {
        r.call("SetEnabled", &(true,)).unwrap();
    });
    check("SetFeature", &|r| {
        r.call("SetFeature", &("user_e", false)).unwrap();
    });
    check("SetSetting bool", &|r| {
        r.call("SetSetting", &("multi_lang", Value::from(true)))
            .unwrap();
    });
    check("SetSetting kbtype_override", &|r| {
        r.call("SetSetting", &("kbtype_override", Value::from("ibm")))
            .unwrap();
    });
}

#[test]
fn the_enable_and_screen_focus_switches_alone_move_it() {
    // Disabling lets go of the keyboards, which changes the current
    // keyboard's type too; with none, only the switch itself moves.
    let mut rig = Rig::start(Options::default());
    for (method, on) in [
        ("SetEnabled", false),
        ("SetEnabled", true),
        ("SetScreenFocus", false),
        ("SetScreenFocus", true),
    ] {
        let call = |r: &Rig| {
            r.call(method, &(on,)).unwrap();
        };
        assert_eq!(moved(&mut rig, call), (1, 1), "{method} {on}");
    }
}

#[test]
fn the_same_value_again_does_not_move_it() {
    let mut rig = rig();
    let off = |r: &Rig| {
        r.call("SetFeature", &("user_e", false)).unwrap();
    };
    assert_eq!(moved(&mut rig, off).0, 1);
    assert_eq!(moved(&mut rig, off), (0, 0));
}

#[test]
fn typing_on_a_keyboard_of_another_type_moves_it() {
    // A type word in the name makes it IBM; the rig's own is Apple.
    let (event, mut facts) = keyboard(5, "ibm kbd");
    facts.vendor = 0x046d;
    let mut rig = Rig::start(Options {
        files: vec![keymap("one", "{}", "\"Cmd-K\" = \"F9\"")],
        devices: vec![kbd().remove(0), (event, facts)],
        ..Options::default()
    });
    let kbtypes: Vec<_> = rig
        .status()
        .engine
        .devices
        .iter()
        .map(|d| d.kbtype)
        .collect();
    assert_ne!(kbtypes[0], kbtypes[1], "the two keyboards differ in type");
    fn tap(dev: &'static str) -> impl Fn(&Rig) {
        move |r: &Rig| {
            let id = r.id(dev);
            r.key(id, code("Q"), 1);
            r.key(id, code("Q"), 0);
        }
    }
    assert_eq!(moved(&mut rig, tap("event4")).0, 0, "already current");
    assert_eq!(moved(&mut rig, tap("event5")).0, 1, "the IBM one");
    assert_eq!(moved(&mut rig, tap("event5")).0, 0, "still the IBM one");
    assert_eq!(moved(&mut rig, tap("event4")).0, 1, "back to the Apple one");
}

#[test]
fn typing_does_not_move_it() {
    let mut rig = rig();
    let dev = rig.id("event4");
    let typing = |r: &Rig| {
        for name in ["Q", "LEFTMETA", "K"] {
            r.key(dev, code(name), 1);
        }
        for name in ["K", "LEFTMETA", "Q"] {
            r.key(dev, code(name), 0);
        }
    };
    assert_eq!(moved(&mut rig, typing), (0, 0));
}

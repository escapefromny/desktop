//! The engine's effects as the session carries them out: notifications,
//! the diagnostics notification and the toggles.

use cabbie_config::Setting;

use super::*;

fn rig(row: &str) -> Rig {
    Rig::start(Options {
        files: vec![groups(), keymap("fx", "{}", row)],
        devices: kbd(),
        ..Options::default()
    })
}

/// Everything shown, once the session's notifier has delivered.
fn shown(rig: &mut Rig) -> Vec<(String, String)> {
    rig.settle();
    let shown = rig.notes.shown.lock().unwrap();
    shown
        .iter()
        .map(|s| (s.summary.clone(), s.body.clone()))
        .collect()
}

#[test]
fn the_diagnostics_builtin_notifies_the_context_report() {
    let mut rig = rig("\"Cmd-I\" = { builtin = \"diagnostics\" }");
    rig.call("SetFocus", &("org.kitty", "kitty", "~/src"))
        .unwrap();
    assert!(!presses(&rig.cmd("I"), "I"));
    let shown = shown(&mut rig);
    assert_eq!(shown[0].0, "cabbie context");
    assert_eq!(
        shown[0].1,
        "wm_class: kitty\napp_id: org.kitty\ntitle: ~/src\ndevice: test kbd\n\
         kbtype: apple\ncontext: terminal\ngroups: terminals\nkeymaps: fx"
    );
}

#[test]
fn a_notify_action_shows_its_text() {
    let mut rig = rig("\"Cmd-N\" = { notify = \"hello there\" }");
    rig.cmd("N");
    assert_eq!(shown(&mut rig)[0].0, "hello there");
}

#[test]
fn caps_lock_changes_notify_until_toggled_off() {
    let mut rig = rig("\"Cmd-T\" = { builtin = \"toggle_capslock_notify\" }");
    let dev = rig.id("event4");
    for v in [1, 0] {
        rig.key(dev, code("CAPSLOCK"), v);
    }
    assert_eq!(shown(&mut rig)[0].0, "Caps Lock on");
    rig.cmd("T");
    for v in [1, 0] {
        rig.key(dev, code("CAPSLOCK"), v);
    }
    rig.settle();
    assert_eq!(
        shown(&mut rig).len(),
        1,
        "toggled off: Caps Lock off is not shown"
    );
}

#[test]
fn caps_lock_notifications_follow_the_config() {
    let settings = format!("{SETTINGS}[notifications]\ncapslock = false\n");
    let mut rig = Rig::start(Options {
        settings: Some(settings),
        devices: kbd(),
        ..Options::default()
    });
    let dev = rig.id("event4");
    for v in [1, 0, 1, 0] {
        rig.key(dev, code("CAPSLOCK"), v);
    }
    assert!(shown(&mut rig).is_empty());
}

#[test]
fn toggle_forced_numpad_flips_persists_announces_and_notifies() {
    let mut rig = rig("\"Cmd-F\" = { builtin = \"toggle_forced_numpad\" }");
    assert!(rig.status().engine.settings.forced_numpad);
    let n = rig.count(|rig| rig.press_cmd("F"));
    assert_eq!(n, 1, "a change the daemon made is announced");
    assert!(!rig.status().engine.settings.forced_numpad);
    assert_eq!(shown(&mut rig)[0].0, "Forced numpad off");
    rig.cmd("F");
    assert!(rig.status().engine.settings.forced_numpad);
    // The save happens off the main thread; the stop waits for it.
    let dir = std::mem::replace(&mut rig.dir, Dir::new("keep"));
    rig.stop();
    let saved = std::fs::read_to_string(dir.join("state/cabbie/runtime.toml")).unwrap();
    assert!(
        saved.contains(&format!("{} = true", Setting::ForcedNumpad)),
        "{saved}"
    );
}

#[test]
fn double_tapping_shift_option_cmd_i_notifies_the_context_report() {
    // A wide window on the real clock: the taps are 60 ms apart (at least
    // min_tap_delay) and well within tap_interval.
    let settings = format!("{SETTINGS}[timeouts]\ntap_interval_ms = 1500\nmin_tap_delay_ms = 50\n");
    let mut rig = Rig::start(Options {
        settings: Some(settings),
        files: vec![groups()],
        devices: kbd(),
        ..Options::default()
    });
    rig.call("SetFocus", &("org.kitty", "kitty", "~/src"))
        .unwrap();
    let dev = rig.id("event4");
    for m in ["LEFTSHIFT", "LEFTALT", "LEFTMETA"] {
        rig.key(dev, code(m), 1);
    }
    rig.key(dev, code("I"), 1);
    rig.key(dev, code("I"), 0);
    rig.settle();
    assert!(
        presses(&rig.seen.take_keys(), "I"),
        "the first tap passes through"
    );
    assert!(shown(&mut rig).is_empty());
    std::thread::sleep(std::time::Duration::from_millis(60));
    rig.key(dev, code("I"), 1);
    rig.key(dev, code("I"), 0);
    let shown = shown(&mut rig);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].0, "cabbie context");
    assert!(
        shown[0].1.starts_with("wm_class: kitty\n"),
        "{}",
        shown[0].1
    );
    assert!(
        !presses(&rig.seen.take_keys(), "I"),
        "the second tap is swallowed"
    );
}

//! The config's `[notifications]` toggles gate each kind of notification
//! (keys.md, Features and settings): Num Lock, forced numpad and config
//! errors. Caps Lock is in `effects`.

use super::*;

fn rig_with(notifications: &str, files: Vec<(String, String)>) -> Rig {
    Rig::start(Options {
        settings: Some(format!("{SETTINGS}[notifications]\n{notifications}")),
        files,
        devices: kbd(),
        ..Options::default()
    })
}

fn summaries(rig: &mut Rig) -> Vec<String> {
    rig.settle();
    rig.notes.summaries()
}

fn toggle_numlock(rig: &Rig) {
    let dev = rig.id("event4");
    for v in [1, 0] {
        rig.key(dev, code("NUMLOCK"), v);
    }
}

#[test]
fn num_lock_changes_notify_by_default() {
    let mut rig = rig_with("", Vec::new());
    toggle_numlock(&rig);
    assert_eq!(summaries(&mut rig), ["Num Lock on"]);
}

#[test]
fn num_lock_notifications_follow_the_config() {
    let mut rig = rig_with("numlock = false\n", Vec::new());
    toggle_numlock(&rig);
    toggle_numlock(&rig);
    assert!(summaries(&mut rig).is_empty());
}

#[test]
fn forced_numpad_notifications_follow_the_config() {
    let row = "\"Cmd-F\" = { builtin = \"toggle_forced_numpad\" }";
    let mut rig = rig_with("forced_numpad = false\n", vec![keymap("fx", "{}", row)]);
    rig.cmd("F");
    assert!(
        !rig.status().engine.settings.forced_numpad,
        "it still toggles"
    );
    assert!(summaries(&mut rig).is_empty());
}

#[test]
fn forced_numpad_set_over_d_bus_notifies_too() {
    let mut rig = rig_with("", Vec::new());
    rig.call(
        "SetSetting",
        &("forced_numpad", zbus::zvariant::Value::from(false)),
    )
    .unwrap();
    assert_eq!(summaries(&mut rig), ["Forced numpad off"]);
}

#[test]
fn config_error_notifications_follow_the_config_but_status_still_says() {
    let mut rig = rig_with("config_errors = false\n", Vec::new());
    rig.dir
        .write("keys/keymaps/bad.toml", "[[keymap]]\nnope = 1\n");
    while rig.status().config_error.is_none() {
        rig.signals.next();
    }
    assert!(summaries(&mut rig).is_empty());
}

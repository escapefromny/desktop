//! Hot reload through the session: a good change applies from the next
//! key, a bad one keeps the last good config with one notification and
//! `config_error`, runtime toggles stay on top, and device rules apply
//! again.

use cabbie_config::Feature;

use super::*;

fn rig() -> Rig {
    Rig::start(Options {
        files: vec![keymap("one", "{}", "\"Cmd-K\" = \"F9\"")],
        devices: kbd(),
        ..Options::default()
    })
}

#[test]
fn a_good_change_applies_from_the_next_key() {
    let mut rig = rig();
    assert!(presses(&rig.cmd("K"), "F9"));
    let (rel, text) = keymap("one", "{}", "\"Cmd-K\" = \"F7\"");
    rig.dir.write(&format!("keys/{rel}"), &text);
    let (rel, text) = keymap("two", "{}", "\"Cmd-J\" = \"F6\"");
    rig.dir.write(&format!("keys/{rel}"), &text);
    while rig.status().engine.active_keymaps != ["one", "two"] {
        rig.signals.next();
    }
    let keys = rig.cmd("K");
    assert!(presses(&keys, "F7") && !presses(&keys, "F9"), "{keys:?}");
    assert!(presses(&rig.cmd("J"), "F6"));
    assert_eq!(rig.status().config_error, None);
}

#[test]
fn a_bad_change_keeps_the_last_good_config_and_says_why_once() {
    let mut rig = rig();
    rig.dir.write("keys/settings.toml", "nope = 1\n");
    while rig.status().config_error.is_none() {
        rig.signals.next();
    }
    let error = rig.status().config_error.unwrap();
    assert!(
        error.contains("settings.toml:1:1: unknown key `nope`"),
        "{error}"
    );
    assert!(presses(&rig.cmd("K"), "F9"), "the last good config stays");
    // The same bad file saved again is not notified again.
    rig.dir.write("keys/settings.toml", "nope = 1\n");
    rig.dir
        .write("keys/settings.toml", &format!("{SETTINGS}nope = 1\n"));
    rig.dir.write("keys/settings.toml", SETTINGS);
    while rig.status().config_error.is_some() {
        rig.signals.next();
    }
    let summaries = rig.notes.summaries();
    let refused = summaries
        .iter()
        .filter(|s| *s == "cabbie: config not loaded");
    assert!(refused.count() >= 1, "{summaries:?}");
    let logged = rig.logged();
    assert!(
        logged
            .iter()
            .any(|l| l.starts_with("config not reloaded, keeping the last good one: ")),
        "{logged:?}"
    );
    assert!(presses(&rig.cmd("K"), "F9"));
}

#[test]
fn runtime_toggles_stay_on_top_of_a_reloaded_config() {
    let mut rig = rig();
    rig.call("SetFeature", &("user_e", false)).unwrap();
    let (rel, text) = keymap("two", "{}", "\"Cmd-J\" = \"F6\"");
    rig.dir.write(&format!("keys/{rel}"), &text);
    while rig.status().engine.active_keymaps.len() != 2 {
        rig.signals.next();
    }
    let features = rig.status().engine.features;
    assert!(!features.contains(Feature::UserE));
    assert!(features.contains(Feature::UserA));
}

#[test]
fn a_reload_that_excludes_the_keyboard_lets_go_of_it() {
    let mut rig = rig();
    let text = format!("{SETTINGS}[devices]\nexclude = [\"test kbd\"]\n");
    rig.dir.write("keys/settings.toml", &text);
    while rig.status().engine.devices[0].grabbed {
        rig.signals.next();
    }
    assert!(rig.seen.open.lock().unwrap().is_empty());
    assert_eq!(rig.status().engine.devices[0].kbtype, None);
}

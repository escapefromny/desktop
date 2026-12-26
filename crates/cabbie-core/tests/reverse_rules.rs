//! The reverse lookup's rules on small configs: which chords count, the
//! full tie-break, and which keys a keyboard can bring to the keymaps.

mod common;
mod reverse_common;

use std::sync::Arc;

use cabbie_config::{Config, KbType, StateValue};
use cabbie_core::DeviceInfo;
use cabbie_core::reverse::{Live, Source, display_chords, producers};

const GUI: &str = "gedit";
const TERM: &str = "kitty";
const REMOTE: &str = "remmina";

/// A config of `groups.toml` (the common test groups) and one keymap file
/// holding `keymaps`, each `(name, when, rows)`.
fn cfg(keymaps: &[(&str, &str, &str)], extra: &[(&str, &str)]) -> Arc<Config> {
    let text: String = keymaps
        .iter()
        .map(|(n, w, rows)| common::keymap(n, w, rows))
        .collect();
    let mut files = vec![
        ("groups.toml", common::GROUPS),
        ("keymaps/t.toml", text.as_str()),
    ];
    files.extend_from_slice(extra);
    common::config(&files)
}

fn apple(config: Arc<Config>) -> Live {
    let mut live = Live::new(config);
    live.keyboard = Some(DeviceInfo {
        name: "kbd".into(),
        detected: Some(KbType::Apple),
        keypad_excluded: false,
    });
    live
}

fn one(live: &Live, app: &str, accel: &str) -> String {
    display_chords(live, app, app, &[accel]).remove(0)
}

/// The producers of `accel`, best first, as text.
fn all(live: &Live, app: &str, accel: &str) -> Vec<String> {
    producers(live, app, app, accel)
        .iter()
        .map(|p| p.to_string())
        .collect()
}

#[test]
fn a_chord_with_cmd_beats_one_without() {
    let live = apple(cfg(
        &[("t", "{}", "\"Ctrl-K\" = \"F9\"\n\"Cmd-J\" = \"F9\"")],
        &[],
    ));
    // F9 itself has fewer modifiers than Ctrl-K.
    assert_eq!(all(&live, GUI, "F9"), ["Cmd-J", "F9", "Ctrl-K"]);
    assert_eq!(one(&live, GUI, "F9"), "Cmd-J");
}

#[test]
fn then_fewer_modifiers() {
    // Even from an earlier keymap, more modifiers lose.
    let live = apple(cfg(
        &[
            ("first", "{}", "\"Shift-Cmd-K\" = \"F9\""),
            ("second", "{}", "\"Cmd-J\" = \"F9\""),
        ],
        &[],
    ));
    assert_eq!(all(&live, GUI, "F9"), ["Cmd-J", "Cmd-Shift-K", "F9"]);
}

#[test]
fn then_the_earlier_keymap_then_the_role_defaults() {
    // `first` loads before `second`, so K wins although J's code is lower.
    let live = apple(cfg(
        &[
            ("first", "{}", "\"Cmd-K\" = \"F9\""),
            ("second", "{}", "\"Cmd-J\" = \"F9\""),
        ],
        &[],
    ));
    assert_eq!(all(&live, GUI, "F9"), ["Cmd-K", "Cmd-J", "F9"]);
    let p = producers(&live, GUI, GUI, "F9");
    assert!(matches!(
        (p[0].rank.source, p[1].rank.source, p[2].rank.source),
        (Source::Keymap(a), Source::Keymap(b), Source::Defaults) if a < b
    ));
    // A keymap entry beats the role defaults on the same key: an app's
    // Cmd-K that types Ctrl-K outranks the defaults' Cmd-K.
    let app = "{ app = \"gedit\" }";
    let live = apple(cfg(&[("t", app, "\"Cmd-K\" = \"Ctrl-K\"")], &[]));
    let p = producers(&live, GUI, "gedit", "<Primary>k");
    assert!(matches!(p[0].rank.source, Source::Keymap(_)));
    // But a keymap for every app that makes the key from another key
    // ranks after the key itself: Cmd-K (the defaults) before Cmd-Y.
    let live = apple(cfg(&[("t", "{}", "\"Cmd-Y\" = \"Ctrl-K\"")], &[]));
    assert_eq!(all(&live, GUI, "<Primary>k"), ["Cmd-K", "Cmd-Y"]);
    // An app's own keymap from another key keeps its place before the
    // defaults: Cmd-Y in gedit, then Cmd-K; elsewhere only Cmd-K.
    let live = apple(cfg(&[("t", app, "\"Cmd-Y\" = \"Ctrl-K\"")], &[]));
    assert_eq!(all(&live, GUI, "<Primary>k"), ["Cmd-Y", "Cmd-K"]);
    assert_eq!(all(&live, "mousepad", "<Primary>k"), ["Cmd-K"]);
    // So does a desktop's or a distro's own keymap, where it applies.
    for when in ["{ desktop = \"gnome\" }", "{ distro = \"ubuntu\" }"] {
        let mut live = apple(cfg(&[("t", when, "\"Cmd-Y\" = \"Ctrl-K\"")], &[]));
        live.env.desktop = "gnome".into();
        live.env.distro = "ubuntu".into();
        assert_eq!(all(&live, GUI, "<Primary>k"), ["Cmd-Y", "Cmd-K"], "{when}");
        live.env.desktop = "kde".into();
        live.env.distro = "arch".into();
        assert_eq!(all(&live, GUI, "<Primary>k"), ["Cmd-K"], "{when}");
    }
}

#[test]
fn then_the_roles_then_the_key_code() {
    let live = apple(cfg(
        &[(
            "t",
            "{}",
            "\"Shift-K\" = \"F9\"\n\"Ctrl-K\" = \"F9\"\n\"Option-K\" = \"F9\"\n\"Cmd-K\" = \"F9\"\n\"Cmd-J\" = \"F9\"",
        )],
        &[],
    ));
    // Cmd first; then F9 with none; then by roles (Option, Ctrl,
    // Shift); the same roles by key code.
    assert_eq!(
        all(&live, GUI, "F9"),
        ["Cmd-J", "Cmd-K", "F9", "Option-K", "Ctrl-K", "Shift-K"]
    );
}

#[test]
fn macros_pauses_and_effects_do_not_count() {
    for rows in [
        "\"Cmd-K\" = [\"F9\", \"F10\"]",
        "\"Cmd-K\" = [\"F10\", \"F9\"]",
        "\"Cmd-K\" = [\"F9\", { sleep_ms = 10 }]",
        "\"Cmd-K\" = [{ notify = \"hi\" }, \"F9\"]",
        "\"Cmd-K\" = [\"F9\", { exec = [\"true\"] }]",
        "\"Cmd-K\" = [\"F9\", { builtin = \"diagnostics\" }]",
        "\"Cmd-K\" = [\"F9\", { text = \"a\" }]",
    ] {
        let live = apple(cfg(&[("t", "{}", rows)], &[]));
        // Only F9 passing through makes F9 alone.
        assert_eq!(all(&live, GUI, "F9"), ["F9"], "{rows}");
    }
    // A one-element sequence, and text that types one key, are one chord.
    for rows in ["\"Cmd-K\" = [\"F9\"]", "\"Cmd-K\" = { text = \"/\" }"] {
        let live = apple(cfg(&[("t", "{}", rows)], &[]));
        let accel = if rows.contains("text") { "slash" } else { "F9" };
        assert_eq!(one(&live, GUI, accel), "Cmd-K", "{rows}");
    }
}

#[test]
fn a_chord_that_sets_state_counts_and_the_state_is_put_back() {
    let settings = "[state.armed]\ntype = \"bool\"\ndefault = false\n";
    let live = apple(cfg(
        &[
            (
                "set",
                "{}",
                "\"Cmd-K\" = [\"F9\", { set = \"armed\", value = true }]",
            ),
            (
                "armed",
                "{ state = { armed = true } }",
                "\"Cmd-L\" = \"F10\"",
            ),
        ],
        &[("settings.toml", settings)],
    ));
    // Cmd-K makes F9 (and arms), but Cmd-L makes F10 only once armed:
    // the state Cmd-K set is not seen by the chords played after it.
    assert_eq!(one(&live, GUI, "F9"), "Cmd-K");
    assert_eq!(one(&live, GUI, "F10"), "F10");
    assert!(!all(&live, GUI, "F10").contains(&"Cmd-L".to_owned()));
    // With the state already set, Cmd-L does it.
    let mut armed = live.clone();
    armed.state[0] = StateValue::Bool(true);
    assert_eq!(one(&armed, GUI, "F10"), "Cmd-L");
}

#[test]
fn identity_counts_where_the_app_really_gets_the_chord() {
    let live = apple(cfg(&[], &[]));
    // GUI: Cmd sends Ctrl, the Ctrl role sends Super.
    assert_eq!(all(&live, GUI, "<Primary>w"), ["Cmd-W"]);
    assert_eq!(all(&live, GUI, "<Super>w"), ["Ctrl-W"]);
    // Terminal: Cmd and the Ctrl role both send Ctrl; Cmd ranks first,
    // and Cmd-Ctrl-W (the same output, an extra modifier doing nothing)
    // is left out.
    assert_eq!(all(&live, TERM, "<Primary>w"), ["Cmd-W", "Ctrl-W"]);
    // Once Cmd-W is mapped elsewhere, physical Ctrl-W is the answer.
    let live = apple(cfg(
        &[(
            "t",
            "{ context = \"terminal\" }",
            "\"Cmd-W\" = \"Ctrl-Shift-W\"",
        )],
        &[],
    ));
    assert_eq!(all(&live, TERM, "<Primary>w"), ["Ctrl-W"]);
    assert_eq!(
        all(&live, TERM, "<Primary><Shift>w"),
        ["Cmd-W", "Ctrl-Shift-W"]
    );
    // Remote: modifier keys pass through, named by their GUI role.
    assert_eq!(all(&live, REMOTE, "<Primary>w"), ["Ctrl-W"]);
    assert_eq!(all(&live, REMOTE, "<Super>w"), ["Cmd-W"]);
}

#[test]
fn multitap_and_bind_count_by_their_single_press() {
    let live = apple(cfg(
        &[(
            "t",
            "{}",
            "\"Cmd-K\" = { multitap = [\"F9\", \"F10\"] }\n\"Cmd-Tab\" = { bind = \"Alt-Tab\" }",
        )],
        &[],
    ));
    assert_eq!(one(&live, GUI, "F9"), "Cmd-K");
    // The second tap's F10 needs two presses.
    assert_eq!(all(&live, GUI, "F10"), ["F10"]);
    assert_eq!(one(&live, GUI, "<Alt>Tab"), "Cmd-TAB");
}

#[test]
fn modmaps_decide_which_keys_a_keyboard_reaches() {
    let modmaps = "[[modmap]]\nname = \"m\"\n[modmap.map]\nF9 = \"F10\"\nCAPSLOCK = \"F16\"\n";
    let live = apple(cfg(
        &[("t", "{}", "\"F16\" = \"Ctrl-F11\"\n\"F15\" = \"Ctrl-F12\"")],
        &[("modmaps/m.toml", modmaps)],
    ));
    // F9 becomes F10: nothing types F9, and F10 is reached twice over.
    assert_eq!(one(&live, GUI, "F9"), "");
    assert_eq!(all(&live, GUI, "F10"), ["F10"]);
    // CapsLock reaches the F16 row; a physical F15 never reaches anything.
    assert_eq!(all(&live, GUI, "<Primary>F11"), ["Cmd-F11", "F16"]);
    assert_eq!(all(&live, GUI, "<Primary>F12"), ["Cmd-F12"]);
}

#[test]
fn keys_that_carry_a_role_are_never_the_key_of_a_chord() {
    let config = cfg(
        &[("t", "{}", "\"CapsLock\" = \"F9\"\n\"LeftMeta\" = \"F10\"")],
        &[],
    );
    let live = apple(config.clone());
    // On an Apple keyboard CapsLock is a key; Left Meta is Cmd. F9 itself
    // ranks before CapsLock, which only a keymap for every app makes F9.
    assert_eq!(all(&live, GUI, "F9"), ["F9", "CAPSLOCK"]);
    assert_eq!(all(&live, GUI, "F10"), ["F10"]);
    // On an IBM keyboard CapsLock is the Ctrl role in GUI apps.
    let mut ibm = live.clone();
    ibm.keyboard.as_mut().unwrap().detected = Some(KbType::Ibm);
    assert_eq!(all(&ibm, GUI, "F9"), ["F9"]);
}

#[test]
fn a_skipped_unicode_action_is_an_effect() {
    let live = apple(cfg(&[("t", "{}", "\"Cmd-K\" = { unicode = \"é\" }")], &[]));
    let accel = "<Primary><Shift>u";
    // With IBus it types Ctrl-Shift-U and more: a macro.
    assert!(!all(&live, GUI, accel).contains(&"Cmd-K".to_owned()));
    assert!(all(&live, GUI, "<Primary>k").is_empty());
    // Without IBus it is skipped (an effect) and K falls through as
    // Ctrl-K: two things, not one chord either.
    let mut no_ibus = live.clone();
    no_ibus.ibus = false;
    assert!(all(&no_ibus, GUI, "<Primary>k").is_empty());
}

#[test]
fn the_answer_does_not_depend_on_what_else_is_asked() {
    let live = apple(cfg(&[("t", "{}", "\"Cmd-K\" = \"F9\"")], &[]));
    let alone = one(&live, GUI, "F9");
    let many = display_chords(&live, GUI, GUI, &["<Primary>w", "F9", "nope", "F9"]);
    assert_eq!(many, ["Cmd-W", alone.as_str(), "", alone.as_str()]);
    // A fresh engine of the same config captures to the same answers.
    let engine = reverse_common::engine_on(live.config.clone(), Some(KbType::Apple));
    let captured = engine.reverse_live(Some(reverse_common::KBD));
    assert_eq!(display_chords(&captured, GUI, GUI, &["F9"]), [alone]);
}

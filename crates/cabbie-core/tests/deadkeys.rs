//! One-shot dead-key state (`reset = "next_key"`, keys.md State) in the
//! shape of the inventory's dead-key flow, and latch semantics for
//! Enter-to-rename.

mod common;

use cabbie_config::StateValue;
use common::*;

const APP: &str = "org.gnome.Calculator";

fn deadkeys() -> std::sync::Arc<cabbie_config::Config> {
    let state = "[state.dk]\ndefault = \"\"\nreset = \"next_key\"\n";
    let pending = [
        "E = { unicode = \"é\" }",
        "Space = { unicode = \"$dk\" }",
        "Esc = { unicode = \"$dk\" }",
        "Q = [{ unicode = \"$dk\" }, \"Q\"]",
        "\"Option-U\" = [{ unicode = \"$dk\" }, { unicode = \"¨\" }, \"Shift-Left\", { set = \"dk\", value = \"¨\" }]",
    ]
    .join("\n");
    let arm = "\"Option-E\" = [{ unicode = \"´\" }, \"Shift-Left\", { set = \"dk\", value = \"´\" }]\n\"Option-U\" = [{ unicode = \"¨\" }, \"Shift-Left\", { set = \"dk\", value = \"¨\" }]";
    config_suspended(&[
        ("settings.toml", state),
        (
            "keymaps/10.toml",
            &keymap("pending", "{ state = { dk = \"´\" } }", &pending),
        ),
        ("keymaps/20.toml", &keymap("arm", "{}", arm)),
    ])
}

const ARM_ACUTE: [&str; 5] = ["Ctrl-Shift-U", "B", "4", "SPACE", "Shift-LEFT"];
const ACUTE: [&str; 4] = ["Ctrl-Shift-U", "B", "4", "SPACE"];

fn dk(r: &cabbie_core::probe::Report) -> &StateValue {
    &r.state[0].1
}

#[test]
fn compose() {
    let r = probe(&deadkeys(), APP, &["Option-E", "E"]);
    assert_eq!(
        outputs(&r),
        [ARM_ACUTE.to_vec(), vec!["Ctrl-Shift-U", "E", "9", "SPACE"]]
    );
    assert_eq!(dk(&r), &StateValue::Str("".into()));
}

#[test]
fn space_and_escape_keep_the_accent_alone() {
    for key in ["Space", "Esc"] {
        let r = probe(&deadkeys(), APP, &["Option-E", key]);
        assert_eq!(outputs(&r)[1], ACUTE, "{key}");
        assert_eq!(dk(&r), &StateValue::Str("".into()));
    }
}

#[test]
fn a_letter_after_the_accent_is_typed_after_it() {
    let r = probe(&deadkeys(), APP, &["Option-E", "Q"]);
    assert_eq!(outputs(&r)[1], [&ACUTE[..], &["Q"]].concat());
}

#[test]
fn any_other_key_clears_it_and_does_its_usual_job() {
    let r = probe(&deadkeys(), APP, &["Option-E", "Cmd-S", "E"]);
    assert_eq!(outputs(&r)[1], ["Ctrl-S"]);
    assert_eq!(outputs(&r)[2], ["E"], "no longer pending");
}

#[test]
fn rearm_types_the_pending_accent_and_arms_the_new_one() {
    let r = probe(&deadkeys(), APP, &["Option-E", "Option-U"]);
    let rearm = [
        &ACUTE[..],
        &["Ctrl-Shift-U", "A", "8", "SPACE", "Shift-LEFT"],
    ]
    .concat();
    assert_eq!(outputs(&r)[1], rearm);
    assert_eq!(dk(&r), &StateValue::Str("¨".into()));
}

#[test]
fn it_survives_modifier_presses_and_repeats_of_the_arming_key() {
    let mut rig = Rig::new(&deadkeys());
    rig.focus(APP).down(KBD, "LEFTALT").down(KBD, "E");
    rig.repeat(KBD, "E")
        .repeat(KBD, "E")
        .up(KBD, "E")
        .up(KBD, "LEFTALT");
    rig.down(KBD, "LEFTSHIFT").up(KBD, "LEFTSHIFT");
    assert_eq!(rig.engine.state()[0], StateValue::Str("´".into()));
    rig.take();
    rig.tap("E");
    assert_eq!(rig.take(), ["Ctrl-Shift-U", "E", "9", "SPACE"]);
    assert_eq!(rig.engine.state()[0], StateValue::Str("".into()));
}

#[test]
fn a_held_key_clears_it_once() {
    let mut rig = Rig::new(&deadkeys());
    rig.focus(APP)
        .down(KBD, "LEFTALT")
        .tap("E")
        .up(KBD, "LEFTALT");
    rig.down(KBD, "X").repeat(KBD, "X");
    assert_eq!(rig.engine.state()[0], StateValue::Str("".into()));
    rig.up(KBD, "X");
    rig.assert_nothing_down();
}

fn rename() -> std::sync::Arc<cabbie_config::Config> {
    let state = "[state.enter_rename]\ndefault = true\nreset = \"app_change\"\n";
    let rows = [
        "Enter = { latch = \"enter_rename\", on = \"F2\", off = \"Enter\", then = \"toggle\" }",
        "\"Shift-Cmd-N\" = [\"Ctrl-Shift-N\", { set = \"enter_rename\", value = false }]",
        "\"Cmd-L\" = [\"Ctrl-L\", { set = \"enter_rename\", value = false }]",
        "\"Cmd-Left\" = { latch = \"enter_rename\", on = \"Alt-Left\", off = \"Home\", then = \"keep\" }",
    ]
    .join("\n");
    config_suspended(&[
        ("settings.toml", state),
        ("groups.toml", GROUPS),
        (
            "keymaps/fm.toml",
            &keymap("fm", "{ app = \"@filemanagers\" }", &rows),
        ),
    ])
}

const NAUTILUS: &str = "org.gnome.Nautilus";

#[test]
fn enter_toggles_between_rename_and_confirm() {
    let r = probe(&rename(), NAUTILUS, &["Enter", "Enter", "Enter"]);
    assert_eq!(outputs(&r), [["F2"], ["ENTER"], ["F2"]]);
}

#[test]
fn a_new_folder_makes_the_next_enter_confirm() {
    let r = probe(&rename(), NAUTILUS, &["Shift-Cmd-N", "Enter", "Enter"]);
    assert_eq!(outputs(&r), [["Ctrl-Shift-N"], ["ENTER"], ["F2"]]);
}

#[test]
fn history_reads_the_variable_without_changing_it() {
    let r = probe(
        &rename(),
        NAUTILUS,
        &["Cmd-Left", "Cmd-Left", "Cmd-L", "Cmd-Left", "Cmd-Left"],
    );
    assert_eq!(
        outputs(&r),
        [
            vec!["Alt-LEFT"],
            vec!["Alt-LEFT"],
            vec!["Ctrl-L"],
            vec!["HOME"],
            vec!["HOME"]
        ]
    );
}

#[test]
fn a_held_enter_renames_once() {
    let mut rig = Rig::new(&rename());
    rig.focus(NAUTILUS)
        .down(KBD, "ENTER")
        .repeat(KBD, "ENTER")
        .repeat(KBD, "ENTER")
        .up(KBD, "ENTER");
    assert_eq!(rig.take(), ["F2"]);
    assert_eq!(rig.engine.state()[0], StateValue::Bool(false));
}

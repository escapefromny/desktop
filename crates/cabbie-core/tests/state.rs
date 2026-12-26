//! State variables: set, latch, `$name` reads, `when.state`, and the
//! `next_key` and `app_change` resets, through two realistic patterns
//! (inventory: dead-key compose and enter-to-rename).

mod common;

use cabbie_config::StateValue;
use common::*;

const APP: &str = "org.gnome.Calculator";
const FILES: &str = "org.gnome.Nautilus";

/// A dead key: Option-E arms `dk` with an acute accent for one key; the
/// next E types é; Space types the accent itself; any other key clears it.
const DEADKEY_STATE: &str = "[state.dk]\ndefault = \"\"\nreset = \"next_key\"\n";

fn deadkey() -> std::sync::Arc<cabbie_config::Config> {
    config_suspended(&[
        ("settings.toml", DEADKEY_STATE),
        (
            "keymaps/10.toml",
            &keymap(
                "compose",
                "{ state = { dk = \"´\" } }",
                "E = { unicode = \"é\" }\nSpace = { unicode = \"$dk\" }",
            ),
        ),
        (
            "keymaps/20.toml",
            &keymap(
                "arm",
                "{}",
                "\"Option-E\" = { set = \"dk\", value = \"´\" }",
            ),
        ),
    ])
}

const E_ACUTE: [&str; 4] = ["Ctrl-Shift-U", "E", "9", "SPACE"];
const ACUTE: [&str; 4] = ["Ctrl-Shift-U", "B", "4", "SPACE"];

#[test]
fn a_dead_key_composes_with_the_next_key() {
    let r = probe(&deadkey(), APP, &["Option-E", "E", "E"]);
    assert_eq!(outputs(&r), [vec![], E_ACUTE.to_vec(), vec!["E"]]);
    assert!(r.to_string().ends_with("state: dk = \"\"\n"));
}

#[test]
fn a_dead_key_then_space_types_the_accent() {
    let r = probe(&deadkey(), APP, &["Option-E", "Space"]);
    assert_eq!(outputs(&r)[1], ACUTE);
}

#[test]
fn any_other_key_clears_a_dead_key() {
    let r = probe(&deadkey(), APP, &["Option-E", "X", "E"]);
    assert_eq!(outputs(&r), [vec![], vec!["X"], vec!["E"]]);
}

#[test]
fn modifier_keys_do_not_clear_a_dead_key() {
    let cfg = deadkey();
    let mut rig = Rig::new(&cfg);
    rig.focus(APP)
        .down(KBD, "LEFTALT")
        .tap("E")
        .up(KBD, "LEFTALT")
        .down(KBD, "LEFTSHIFT")
        .up(KBD, "LEFTSHIFT");
    assert_eq!(rig.engine.state()[0], StateValue::Str("´".into()));
    rig.tap("E");
    assert_eq!(rig.take(), [&["LEFTSHIFT"][..], &E_ACUTE].concat());
    assert_eq!(rig.engine.state()[0], StateValue::Str("".into()));
}

#[test]
fn a_dead_key_can_be_rearmed_by_its_own_press() {
    let r = probe(&deadkey(), APP, &["Option-E", "Option-E", "E"]);
    assert_eq!(outputs(&r)[2], E_ACUTE);
}

/// A latch that toggles a `next_key` variable: Cmd-L flips `flag`.
fn latched_flag() -> std::sync::Arc<cabbie_config::Config> {
    config(&[
        (
            "settings.toml",
            "[state.flag]\ndefault = false\nreset = \"next_key\"\n",
        ),
        (
            "keymaps/t.toml",
            &keymap(
                "t",
                "{}",
                "\"Cmd-L\" = { latch = \"flag\", on = \"F1\", off = \"F2\", then = \"toggle\" }",
            ),
        ),
    ])
}

#[test]
fn a_latch_toggle_is_not_cleared_by_its_own_press() {
    let r = probe(&latched_flag(), APP, &["Cmd-L"]);
    assert_eq!(outputs(&r), [vec!["F2"]]);
    assert!(r.to_string().ends_with("state: flag = true\n"));
}

#[test]
fn the_next_key_clears_a_latch_toggle() {
    let r = probe(&latched_flag(), APP, &["Cmd-L", "X"]);
    assert_eq!(outputs(&r), [vec!["F2"], vec!["X"]]);
    assert!(r.to_string().ends_with("state: flag = false\n"));
}

/// Enter renames in the file manager until a new folder is made, then
/// confirms the new name once (inventory: enter-to-rename).
fn rename() -> std::sync::Arc<cabbie_config::Config> {
    config(&[
        ("groups.toml", GROUPS),
        (
            "settings.toml",
            "[state.rename]\ndefault = true\nreset = \"app_change\"\n",
        ),
        (
            "keymaps/10.toml",
            &keymap(
                "rename",
                "{ app = \"@filemanagers\", state = { rename = true } }",
                "Enter = \"F2\"",
            ),
        ),
        (
            "keymaps/20.toml",
            &keymap(
                "files",
                "{ app = \"@filemanagers\" }",
                "\"Shift-Cmd-N\" = [\"Shift-Ctrl-N\", { set = \"rename\", value = false }]\nEnter = [\"Enter\", { set = \"rename\", value = true }]",
            ),
        ),
    ])
}

#[test]
fn enter_renames_until_a_new_folder_then_confirms_once() {
    let r = probe(
        &rename(),
        FILES,
        &["Enter", "Shift-Cmd-N", "Enter", "Enter"],
    );
    assert_eq!(
        outputs(&r),
        [vec!["F2"], vec!["Ctrl-Shift-N"], vec!["ENTER"], vec!["F2"],]
    );
    assert!(r.to_string().ends_with("state: rename = true\n"));
}

#[test]
fn app_change_resets_and_same_class_keeps() {
    let cfg = rename();
    let mut rig = Rig::new(&cfg);
    rig.focus(FILES)
        .down(KBD, "LEFTSHIFT")
        .down(KBD, "LEFTMETA")
        .tap("N")
        .up(KBD, "LEFTMETA")
        .up(KBD, "LEFTSHIFT");
    assert_eq!(rig.engine.state()[0], StateValue::Bool(false));
    // A title change in the same app keeps the value.
    let mut focus = rig.engine.focus().clone();
    focus.title = "Other".into();
    rig.engine.set_focus(focus, &mut rig.out);
    assert_eq!(rig.engine.state()[0], StateValue::Bool(false));
    rig.focus(APP);
    assert_eq!(rig.engine.state()[0], StateValue::Bool(true));
}

#[test]
fn set_copies_another_variable() {
    let settings = "[state.a]\ndefault = \"x\"\n[state.b]\ndefault = \"\"\n";
    let cfg = config(&[
        ("settings.toml", settings),
        (
            "keymaps/t.toml",
            &keymap("t", "{}", "\"Cmd-A\" = { set = \"b\", value = \"$a\" }"),
        ),
    ]);
    let r = probe(&cfg, APP, &["Cmd-A"]);
    assert!(
        r.to_string()
            .ends_with("state: a = \"x\"\nstate: b = \"x\"\n")
    );
}

#[test]
fn set_state_refuses_the_wrong_kind_and_unknown_ids() {
    let cfg = rename();
    let mut rig = Rig::new(&cfg);
    let id = cfg.states().find("rename").unwrap();
    assert_eq!(
        rig.engine.set_state(id, StateValue::Str("x".into())),
        Err(cabbie_core::StateError::WrongKind(id))
    );
    assert_eq!(rig.engine.set_state(id, StateValue::Bool(false)), Ok(()));
    let other = config(&[(
        "settings.toml",
        "[state.a]\ndefault = true\n[state.b]\ndefault = true\n",
    )]);
    let unknown = other.states().find("b").unwrap();
    assert_eq!(
        rig.engine.set_state(unknown, StateValue::Bool(true)),
        Err(cabbie_core::StateError::Unknown(unknown))
    );
}

#[test]
fn a_reload_resets_state_to_the_new_defaults() {
    let cfg = rename();
    let mut rig = Rig::new(&cfg);
    let id = cfg.states().find("rename").unwrap();
    rig.engine.set_state(id, StateValue::Bool(false)).unwrap();
    rig.engine.set_config(rename());
    assert_eq!(rig.engine.state()[0], StateValue::Bool(true));
}

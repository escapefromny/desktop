//! The reverse lookup follows the live engine: enabled and screen focus,
//! the desktop, the keyboard's type, features, settings, locks and state,
//! all on the shipped tree, and it never changes the engine it reads.

mod reverse_common;

use cabbie_config::{Feature, KbType, Setting, SettingValue, StateValue};
use cabbie_core::Output;
use cabbie_core::reverse::{display_chords, producers};
use reverse_common::*;

const EDITOR: &str = "gnome-text-editor";

fn answers(live: &cabbie_core::reverse::Live, app: &str, accels: &[&str]) -> Vec<String> {
    display_chords(live, app, app, accels)
}

#[test]
fn disabled_or_unfocused_cabbie_shows_nothing() {
    let mut e = engine();
    let accels = ["<Primary>w", "F11", "<Super>w"];
    assert_eq!(
        answers(&live(&e), EDITOR, &accels),
        ["Cmd-W", "F11", "Ctrl-W"]
    );
    let mut off = live(&e);
    off.enabled = false;
    assert_eq!(answers(&off, EDITOR, &accels), ["", "", ""]);
    assert!(producers(&off, EDITOR, EDITOR, "<Primary>w").is_empty());
    // Keys pass through untouched without screen focus: disabled too.
    e.set_screen_focus(false, &mut Output::default());
    let unfocused = live(&e);
    assert!(!unfocused.screen_focus);
    assert_eq!(answers(&unfocused, EDITOR, &accels), ["", "", ""]);
    assert!(producers(&unfocused, EDITOR, EDITOR, "F11").is_empty());
    e.set_screen_focus(true, &mut Output::default());
    assert_eq!(
        answers(&live(&e), EDITOR, &accels),
        ["Cmd-W", "F11", "Ctrl-W"]
    );
}

#[test]
fn a_desktop_gated_keymap_needs_the_detected_desktop() {
    let mut e = engine();
    let accels = ["<Super>space", "<Super>l", "<Primary><Shift>c"];
    // Terminals on GNOME send Super-Space from Ctrl-Space, and on Ubuntu
    // or Fedora with GNOME Ctrl-Cmd-Q locks the screen with Super-L.
    assert_eq!(answers(&live(&e), "kitty", &accels), ["", "", "Cmd-C"]);
    e.set_environment(ubuntu_gnome());
    let gnome = live(&e);
    check(
        &gnome,
        "kitty",
        &[
            ("<Super>space", "Ctrl-SPACE"),
            ("<Super>l", "Cmd-Ctrl-Q"),
            ("<Primary><Shift>c", "Cmd-C"),
        ],
    );
    // GNOME on another distro: the GNOME keymap, not the Ubuntu one.
    let mut arch = gnome.clone();
    arch.env.distro = "arch".into();
    assert_eq!(
        answers(&arch, "kitty", &accels),
        ["Ctrl-SPACE", "", "Cmd-C"]
    );
}

#[test]
fn the_keyboard_type_decides_the_role_tables_and_kbtype_keymaps() {
    let apple = live(&engine_on(shipped(), Some(KbType::Apple)));
    let ibm = live(&engine_on(shipped(), Some(KbType::Ibm)));
    let chromebook = live(&engine_on(shipped(), Some(KbType::Chromebook)));
    // Chromebook and IBM keyboards switch tabs with Option-Tab.
    check(&apple, EDITOR, &[("<Primary>Tab", "Ctrl-TAB")]);
    check(&ibm, EDITOR, &[("<Primary>Tab", "Option-TAB")]);
    check(&chromebook, EDITOR, &[("<Primary>Tab", "Option-TAB")]);
    // In a remote client keys pass through; each is named by the role it
    // has in GUI apps on that keyboard.
    let remote = |live: &cabbie_core::reverse::Live| {
        display_chords(
            live,
            "",
            "org.remmina.Remmina",
            &["<Super>w", "<Alt>x", "<Primary>d"],
        )
    };
    assert_eq!(remote(&apple), ["Cmd-W", "Option-X", "Ctrl-D"]);
    let windows = live(&engine_on(shipped(), Some(KbType::Windows)));
    assert_eq!(remote(&windows), ["Option-W", "Cmd-X", "Ctrl-D"]);
    // IBM: Left Meta has no role, so Super has no name; Left Ctrl is
    // Option there.
    assert_eq!(remote(&ibm), ["", "Cmd-X", "Option-D"]);
}

#[test]
fn a_pc_keyboard_and_no_keyboard_follow_pc_layout() {
    let mut e = engine_on(shipped(), None);
    let remote = |live: &cabbie_core::reverse::Live| {
        display_chords(live, "", "org.remmina.Remmina", &["<Super>w", "<Alt>x"])
    };
    let pc = live(&e);
    assert_eq!(remote(&pc), ["Cmd-W", "Option-X"], "label: apple");
    let mut none = pc.clone();
    none.keyboard = None;
    assert_eq!(remote(&none), ["Cmd-W", "Option-X"]);
    e.set_setting(
        Setting::PcLayout,
        Setting::PcLayout.choice("position").unwrap(),
    )
    .unwrap();
    let position = live(&e);
    assert_eq!(
        remote(&position),
        ["Option-W", "Cmd-X"],
        "position: windows"
    );
    let mut none = position.clone();
    none.keyboard = None;
    assert_eq!(remote(&none), ["Option-W", "Cmd-X"]);
}

#[test]
fn features_and_settings_apply() {
    let mut e = engine();
    check(
        &live(&e),
        EDITOR,
        &[("Home", "Cmd-LEFT"), ("<Alt>F4", "Cmd-Q")],
    );
    check(&live(&e), "org.gnome.Nautilus", &[("<Primary>1", "Cmd-2")]);
    e.set_feature(Feature::MacosGlobals, false);
    e.set_feature(Feature::FinderMods, false);
    check(
        &live(&e),
        EDITOR,
        &[("Home", "HOME"), ("<Alt>F4", "Option-F4")],
    );
    check(&live(&e), "org.gnome.Nautilus", &[("<Primary>1", "Cmd-1")]);
    // Option characters: with them on, Option-E types a dead key (a
    // macro), so nothing makes Alt-E. Off, Left Option reaches the AltGr
    // layer; with that feature off too, Option-E is Alt-E.
    check(&live(&e), EDITOR, &[("<Alt>e", "")]);
    e.set_setting(
        Setting::OptionChars,
        Setting::OptionChars.choice("off").unwrap(),
    )
    .unwrap();
    check(&live(&e), EDITOR, &[("<Alt>e", "")]);
    e.set_feature(Feature::Level3LeftAlt, false);
    check(&live(&e), EDITOR, &[("<Alt>e", "Option-E")]);
}

#[test]
fn modmaps_and_locks_decide_which_keys_reach_the_keymaps() {
    let mut e = engine();
    // forced_numpad: the keypad types digits, so no key makes KP_1.
    check(
        &live(&e),
        EDITOR,
        &[("<Primary>KP_1", ""), ("<Primary>1", "Cmd-1")],
    );
    e.set_setting(Setting::ForcedNumpad, SettingValue::Bool(false))
        .unwrap();
    e.set_locks(true, false);
    check(&live(&e), EDITOR, &[("<Primary>KP_1", "Cmd-KP1")]);
    // NumLock off: KP1 is End.
    e.set_locks(false, false);
    let off = live(&e);
    assert_eq!(off.numlock, Some(false));
    assert_eq!(
        answers(&off, EDITOR, &["<Primary>KP_1", "End"]),
        ["", "Cmd-RIGHT"]
    );
}

#[test]
fn state_variables_are_the_live_values_for_the_focused_app() {
    let mut e = engine();
    focus(&mut e, "org.gnome.Nautilus");
    let fm = "org.gnome.Nautilus";
    check(&live(&e), fm, &[("F2", "ENTER")]);
    let id = e.config().states().find("enter_rename").unwrap();
    e.set_state(id, StateValue::Bool(false)).unwrap();
    let disarmed = live(&e);
    // Enter is Enter again; F2 only passes through.
    check(&disarmed, fm, &[("F2", "F2"), ("Return", "Cmd-DOWN")]);
    // Asked from another app, Enter-to-rename is re-armed (it resets on
    // an app change), as it will be once the file manager has the focus.
    focus(&mut e, "firefox");
    e.set_state(id, StateValue::Bool(false)).unwrap();
    check(&live(&e), fm, &[("F2", "ENTER")]);
}

#[test]
fn what_does_not_parse_or_nothing_makes_is_empty() {
    let live = live(&engine());
    let accels = [
        "<Bogus>w",
        "<Primary>",
        "",
        "eacute",
        "<Meta>x",
        "<Hyper>F1",
        "<Primary>w ",
        // Cmd-Q is Alt-F4 and the Ctrl role sends Super: no Ctrl-Q.
        "<Primary>q",
        "<Primary>w",
    ];
    let got = answers(&live, EDITOR, &accels);
    assert_eq!(got, ["", "", "", "", "", "", "", "", "Cmd-W"]);
    assert!(answers(&live, EDITOR, &[] as &[&str]).is_empty());
    let twice = answers(&live, EDITOR, &["<Primary>w", "<Primary>w", "<Primary>W"]);
    assert_eq!(twice, ["Cmd-W", "Cmd-W", "Cmd-W"]);
}

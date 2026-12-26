//! Every row of every role table, through the whole pipeline: each
//! physical modifier key held with C, per keyboard type, context and
//! `multi_lang` (inventory roles.md, with keys.md's `multi_lang` rule and
//! gap G2: right Option emits Right Alt).

mod common;

use cabbie_config::settings::{PcLayout, SettingValue};
use cabbie_config::{KbType, Setting};
use cabbie_core::probe::Keyboard;
use common::*;

const KEYS: [&str; 9] = [
    "LEFTMETA",
    "RIGHTMETA",
    "LEFTALT",
    "RIGHTALT",
    "LEFTCTRL",
    "RIGHTCTRL",
    "LEFTSHIFT",
    "RIGHTSHIFT",
    "CAPSLOCK",
];

const GUI: &str = "org.gnome.Calculator";
const TERMINAL: &str = "gnome-terminal";
const REMOTE: &str = "remmina";

/// `KEY + C` for each of [`KEYS`] gives the expected output; `caps` means
/// CapsLock has no role and both keys go out as themselves.
fn check(kbtype: Keyboard, app: &str, multi_lang: bool, expected: [&str; 9]) {
    let cfg = config(&[("groups.toml", GROUPS)]);
    for (k, want) in KEYS.iter().zip(expected) {
        let report = probe_with(&cfg, app, &[&format!("keys:{k}+C")], |s| {
            s.keyboard = kbtype;
            s.settings
                .push((Setting::MultiLang, SettingValue::Bool(multi_lang)));
        });
        let got = report.steps[0].output.join(", ");
        let want = if want == "caps" { "CAPSLOCK, C" } else { want };
        assert_eq!(got, want, "{kbtype:?} {app} multi_lang={multi_lang} {k}+C");
    }
}

use Keyboard::Type;

#[rustfmt::skip]
#[test]
fn apple_in_gui_apps_and_terminals_either_multi_lang() {
    let gui = ["Ctrl-C", "Ctrl-C", "Alt-C", "AltGr-C", "Super-C", "Super-C", "Shift-C", "Shift-C", "caps"];
    let terminal = ["Ctrl-C", "Ctrl-C", "Alt-C", "AltGr-C", "Ctrl-C", "Ctrl-C", "Shift-C", "Shift-C", "caps"];
    for ml in [false, true] {
        check(Type(KbType::Apple), GUI, ml, gui);
        check(Type(KbType::Apple), TERMINAL, ml, terminal);
    }
}

#[rustfmt::skip]
#[test]
fn windows_by_position() {
    // Right Meta is right Option, which emits Right Alt (G2).
    let gui = ["Alt-C", "AltGr-C", "Ctrl-C", "Ctrl-C", "Super-C", "Super-C", "Shift-C", "Shift-C", "caps"];
    let gui_ml = ["Alt-C", "AltGr-C", "Ctrl-C", "AltGr-C", "Super-C", "Super-C", "Shift-C", "Shift-C", "caps"];
    let terminal = ["Alt-C", "AltGr-C", "Ctrl-C", "Ctrl-C", "Ctrl-C", "Ctrl-C", "Shift-C", "Shift-C", "caps"];
    let terminal_ml = ["Alt-C", "AltGr-C", "Ctrl-C", "AltGr-C", "Ctrl-C", "Ctrl-C", "Shift-C", "Shift-C", "caps"];
    check(Type(KbType::Windows), GUI, false, gui);
    check(Type(KbType::Windows), GUI, true, gui_ml);
    check(Type(KbType::Windows), TERMINAL, false, terminal);
    check(Type(KbType::Windows), TERMINAL, true, terminal_ml);
}

#[rustfmt::skip]
#[test]
fn ibm() {
    // Meta has no role and passes through as Super.
    let gui = ["Super-C", "Super-C", "Ctrl-C", "Ctrl-C", "Alt-C", "AltGr-C", "Shift-C", "Shift-C", "Super-C"];
    let gui_ml = ["Super-C", "Super-C", "Ctrl-C", "AltGr-C", "Alt-C", "AltGr-C", "Shift-C", "Shift-C", "Super-C"];
    let terminal = ["Super-C", "Super-C", "Ctrl-C", "Ctrl-C", "Ctrl-C", "AltGr-C", "Shift-C", "Shift-C", "Alt-C"];
    let terminal_ml = ["Super-C", "Super-C", "Ctrl-C", "AltGr-C", "Ctrl-C", "AltGr-C", "Shift-C", "Shift-C", "Alt-C"];
    check(Type(KbType::Ibm), GUI, false, gui);
    check(Type(KbType::Ibm), GUI, true, gui_ml);
    check(Type(KbType::Ibm), TERMINAL, false, terminal);
    check(Type(KbType::Ibm), TERMINAL, true, terminal_ml);
}

#[rustfmt::skip]
#[test]
fn chromebook() {
    let gui = ["Super-C", "Super-C", "Ctrl-C", "Ctrl-C", "Alt-C", "AltGr-C", "Shift-C", "Shift-C", "caps"];
    let gui_ml = ["Super-C", "Super-C", "Ctrl-C", "AltGr-C", "Alt-C", "AltGr-C", "Shift-C", "Shift-C", "caps"];
    let terminal = ["Alt-C", "Super-C", "Ctrl-C", "Ctrl-C", "Ctrl-C", "AltGr-C", "Shift-C", "Shift-C", "caps"];
    let terminal_ml = ["Alt-C", "Super-C", "Ctrl-C", "AltGr-C", "Ctrl-C", "AltGr-C", "Shift-C", "Shift-C", "caps"];
    check(Type(KbType::Chromebook), GUI, false, gui);
    check(Type(KbType::Chromebook), GUI, true, gui_ml);
    check(Type(KbType::Chromebook), TERMINAL, false, terminal);
    check(Type(KbType::Chromebook), TERMINAL, true, terminal_ml);
}

#[rustfmt::skip]
#[test]
fn remote_passes_every_physical_key_through() {
    let raw = ["Super-C", "Super-C", "Alt-C", "AltGr-C", "Ctrl-C", "Ctrl-C", "Shift-C", "Shift-C", "caps"];
    for &t in KbType::ALL {
        for ml in [false, true] {
            check(Type(t), REMOTE, ml, raw);
        }
    }
}

#[rustfmt::skip]
#[test]
fn pc_keyboards_map_by_label_unless_position_is_set() {
    let label = ["Ctrl-C", "Ctrl-C", "Alt-C", "AltGr-C", "Super-C", "Super-C", "Shift-C", "Shift-C", "caps"];
    check(Keyboard::Pc, GUI, false, label);
    let cfg = config(&[("groups.toml", GROUPS)]);
    let report = probe_with(&cfg, GUI, &["keys:LEFTALT+C", "keys:LEFTMETA+C"], |s| {
        s.keyboard = Keyboard::Pc;
        s.settings.push((Setting::PcLayout, SettingValue::Choice(PcLayout::Position.name())));
    });
    assert_eq!(report.kbtype, KbType::Windows);
    assert_eq!(outputs(&report), [["Ctrl-C"], ["Alt-C"]]);
}

#[test]
fn a_lone_role_key_taps_its_default_output() {
    let cfg = config(&[("groups.toml", GROUPS)]);
    let report = probe(
        &cfg,
        GUI,
        &["keys:LEFTMETA", "keys:LEFTCTRL", "keys:RIGHTALT", "keys:FN"],
    );
    assert_eq!(
        outputs(&report),
        [vec!["LEFTCTRL"], vec!["LEFTMETA"], vec!["RIGHTALT"], vec![]]
    );
    let report = probe(&cfg, TERMINAL, &["keys:LEFTCTRL"]);
    assert_eq!(report.steps[0].output, ["LEFTCTRL"]);
}

#[test]
fn fn_is_a_role_that_emits_nothing() {
    let cfg = config(&[("groups.toml", GROUPS)]);
    assert_eq!(out1(&cfg, GUI, "keys:FN+F1"), ["F1"]);
    let fn_row = keymap("t", "{}", "\"Fn-F1\" = \"F13\"");
    let cfg = config(&[("keymaps/t.toml", &fn_row)]);
    assert_eq!(out1(&cfg, GUI, "keys:FN+F1"), ["F13"]);
}

//! How answers name the Print Screen key, and which outputs type `Print`.

use cabbie_config::{InputCombo, Key};

use crate::reverse::keysyms::{place, typed_as};
use crate::reverse::label;

fn combo(text: &str) -> InputCombo {
    text.parse().unwrap()
}

#[test]
fn the_print_screen_key_is_shown_as_print() {
    for (chord, shown) in [
        ("SYSRQ", "PRINT"),
        ("Cmd-SYSRQ", "Cmd-PRINT"),
        ("Cmd-Shift-SysRq", "Cmd-Shift-PRINT"),
        ("Option-SYSRQ", "Option-PRINT"),
        // KEY_PRINT is already named PRINT.
        ("PRINT", "PRINT"),
        ("Shift-Print", "Shift-PRINT"),
        // Every other key keeps its kernel name.
        ("Cmd-Shift-4", "Cmd-Shift-4"),
        ("Cmd-W", "Cmd-W"),
        ("SCROLLLOCK", "SCROLLLOCK"),
        ("Ctrl-Shift-SLASH", "Ctrl-Shift-SLASH"),
    ] {
        assert_eq!(label(&combo(chord)), shown, "{chord}");
    }
}

#[test]
fn a_label_parses_back_to_a_key_that_types_the_same_keysym() {
    let shown = label(&combo("Cmd-SYSRQ"));
    let back = combo(&shown);
    assert_eq!(back.key, Key::PRINT);
    assert_eq!(typed_as(back.key), Key::SYSRQ);
    assert_eq!(back.roles, combo("Cmd-SYSRQ").roles);
}

#[test]
fn key_print_types_what_the_print_screen_key_types() {
    assert_eq!(typed_as(Key::PRINT), Key::SYSRQ);
    assert_eq!(typed_as(Key::SYSRQ), Key::SYSRQ);
    assert_eq!(place("Print").map(|p| p.key), Some(Key::SYSRQ));
}

#[test]
fn every_other_key_types_only_itself() {
    for key in Key::all().filter(|&k| k != Key::PRINT) {
        assert_eq!(typed_as(key), key, "{key}");
    }
}

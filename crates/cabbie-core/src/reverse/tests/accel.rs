//! Accelerator parsing. The expected results were read from GTK 4.22's
//! own `Gtk.accelerator_parse` (and GTK 3.24's for `<Mod1>`) on this
//! machine: which strings parse, to which keyval and modifiers.

use cabbie_config::OutputChord;

use super::super::accel::{AccelError, parse};
use super::super::keysyms;

fn chord(text: &str) -> OutputChord {
    text.parse().unwrap()
}

fn ok(accel: &str) -> String {
    match parse(accel) {
        Ok(c) => c.to_string(),
        Err(e) => panic!("{accel}: {e}"),
    }
}

#[test]
fn modifier_names_and_their_gtk_synonyms() {
    for (accel, expected) in [
        ("<Primary>w", "Ctrl-W"),
        ("<Control>w", "Ctrl-W"),
        ("<Ctrl>w", "Ctrl-W"),
        ("<Ctl>w", "Ctrl-W"),
        ("<Shift>w", "Shift-W"),
        ("<Shft>w", "Shift-W"),
        ("<Alt>x", "Alt-X"),
        ("<Mod1>x", "Alt-X"),
        ("<Super>x", "Super-X"),
        ("<Primary><Shift>z", "Ctrl-Shift-Z"),
        ("<Ctl><Shft>a", "Ctrl-Shift-A"),
        ("<Primary><Alt><Shift><Super>k", "Ctrl-Alt-Shift-Super-K"),
    ] {
        assert_eq!(ok(accel), expected, "{accel}");
    }
}

#[test]
fn modifier_names_ignore_case_and_may_repeat() {
    for accel in [
        "<primary>w",
        "<PRIMARY>w",
        "<pRiMaRy>w",
        "<CTRL>w",
        "<Primary><Primary>w",
        "<Control><Primary>w",
    ] {
        assert_eq!(ok(accel), "Ctrl-W", "{accel}");
    }
    assert_eq!(ok("<SHIFT>x"), "Shift-X");
    assert_eq!(ok("<alt>x"), "Alt-X");
    assert_eq!(ok("<mod1>x"), "Alt-X");
}

#[test]
fn keysym_names_are_case_sensitive_but_letters_are_lowered() {
    // GTK lowers the keyval: `W` is `w`, with no Shift.
    assert_eq!(ok("W"), "W");
    assert_eq!(ok("<Primary>W"), "Ctrl-W");
    assert_eq!(ok("<Primary><Shift>Z"), "Ctrl-Shift-Z");
    assert_eq!(ok("Page_Up"), "PAGEUP");
    assert_eq!(ok("F11"), "F11");
    assert_eq!(ok("Return"), "ENTER");
    for bad in ["page_up", "f11", "return", "Question", "Space", "PAGE_UP"] {
        assert_eq!(
            parse(bad),
            Err(AccelError::UnknownKeysym(bad.into())),
            "{bad}"
        );
    }
}

#[test]
fn shifted_symbols_are_their_key_plus_shift() {
    for (accel, expected) in [
        ("<Control>question", "Ctrl-Shift-SLASH"),
        ("<Primary><Shift>question", "Ctrl-Shift-SLASH"),
        ("question", "Shift-SLASH"),
        ("<Primary>plus", "Ctrl-Shift-EQUAL"),
        ("<Primary>equal", "Ctrl-EQUAL"),
        ("<Primary>minus", "Ctrl-MINUS"),
        ("<Primary>underscore", "Ctrl-Shift-MINUS"),
        ("exclam", "Shift-1"),
        ("at", "Shift-2"),
        ("numbersign", "Shift-3"),
        ("dollar", "Shift-4"),
        ("percent", "Shift-5"),
        ("asciicircum", "Shift-6"),
        ("ampersand", "Shift-7"),
        ("asterisk", "Shift-8"),
        ("parenleft", "Shift-9"),
        ("parenright", "Shift-0"),
        ("asciitilde", "Shift-GRAVE"),
        ("braceleft", "Shift-LEFTBRACE"),
        ("braceright", "Shift-RIGHTBRACE"),
        ("bar", "Shift-BACKSLASH"),
        ("colon", "Shift-SEMICOLON"),
        ("quotedbl", "Shift-APOSTROPHE"),
        ("less", "Shift-COMMA"),
        ("greater", "Shift-DOT"),
        ("<Primary>ISO_Left_Tab", "Ctrl-Shift-TAB"),
        ("<Primary><Shift>Tab", "Ctrl-Shift-TAB"),
    ] {
        assert_eq!(ok(accel), expected, "{accel}");
    }
}

#[test]
fn unshifted_symbols_and_aliases() {
    for (accel, expected) in [
        ("space", "SPACE"),
        ("comma", "COMMA"),
        ("period", "DOT"),
        ("slash", "SLASH"),
        ("semicolon", "SEMICOLON"),
        ("apostrophe", "APOSTROPHE"),
        ("quoteright", "APOSTROPHE"),
        ("grave", "GRAVE"),
        ("quoteleft", "GRAVE"),
        ("bracketleft", "LEFTBRACE"),
        ("bracketright", "RIGHTBRACE"),
        ("backslash", "BACKSLASH"),
        ("0", "0"),
        ("9", "9"),
        ("Prior", "PAGEUP"),
        ("Next", "PAGEDOWN"),
        ("Page_Down", "PAGEDOWN"),
    ] {
        assert_eq!(ok(accel), expected, "{accel}");
    }
}

#[test]
fn named_keys() {
    for (accel, expected) in [
        ("Tab", "TAB"),
        ("BackSpace", "BACKSPACE"),
        ("Escape", "ESC"),
        ("Delete", "DELETE"),
        ("Insert", "INSERT"),
        ("Home", "HOME"),
        ("End", "END"),
        ("Left", "LEFT"),
        ("Right", "RIGHT"),
        ("Up", "UP"),
        ("Down", "DOWN"),
        ("Menu", "COMPOSE"),
        ("Print", "SYSRQ"),
        ("Pause", "PAUSE"),
        ("Scroll_Lock", "SCROLLLOCK"),
        ("F1", "F1"),
        ("F12", "F12"),
        ("<Primary>KP_1", "Ctrl-KP1"),
        ("KP_0", "KP0"),
        ("KP_Decimal", "KPDOT"),
        ("KP_Add", "KPPLUS"),
        ("KP_Subtract", "KPMINUS"),
        ("KP_Multiply", "KPASTERISK"),
        ("KP_Divide", "KPSLASH"),
        ("KP_Enter", "KPENTER"),
        ("KP_Equal", "KPEQUAL"),
        ("Undo", "UNDO"),
        ("Find", "FIND"),
        ("Help", "HELP"),
        ("XF86AudioPlay", "PLAYPAUSE"),
        ("AudioPlay", "PLAYPAUSE"),
        ("XF86Back", "BACK"),
        ("Back", "BACK"),
        ("XF86Reload", "REFRESH"),
        ("XF86AudioRaiseVolume", "VOLUMEUP"),
        ("XF86Copy", "COPY"),
    ] {
        assert_eq!(ok(accel), expected, "{accel}");
    }
}

#[test]
fn malformed_accelerators_are_invalid() {
    for bad in [
        "<Primary>w ",
        " <Primary>w",
        "<Primary> w",
        "<Primary>w<Shift>",
        "<Primary><>w",
        "<Primary>>w",
        "w<Primary>",
        "<Bogus>w",
        "<Shift",
        "<Primary>0x77",
        "<Ctrl>ctrl",
        "nosuchkey",
    ] {
        assert!(
            matches!(
                parse(bad),
                Err(AccelError::Invalid(_) | AccelError::UnknownKeysym(_))
            ),
            "{bad:?}: {:?}",
            parse(bad)
        );
    }
    assert!(matches!(parse("<Bogus>w"), Err(AccelError::Invalid(_))));
    assert!(matches!(parse("<Shift"), Err(AccelError::Invalid(_))));
    assert!(matches!(parse(""), Err(AccelError::Unproducible(_))));
}

#[test]
fn what_gtk_takes_but_cabbie_cannot_type() {
    for accel in [
        "<Meta>x",
        "<Hyper>x",
        "<Release>x",
        "<Mod2>x",
        "<Mod5>x",
        "<Primary><Meta>x",
    ] {
        assert!(
            matches!(parse(accel), Err(AccelError::Unproducible(_))),
            "{accel}: {:?}",
            parse(accel)
        );
    }
    for accel in ["<Primary>", "<Alt>", "<Shift><Primary>"] {
        assert!(
            matches!(parse(accel), Err(AccelError::Unproducible(_))),
            "{accel}"
        );
    }
    // Keysyms GTK knows that the US layout does not type, or that
    // cabbie leaves out.
    for name in [
        "eacute",
        "Aacute",
        "ssharp",
        "dead_acute",
        "Super_L",
        "Caps_Lock",
        "F13",
        "F24",
        "KP_End",
        "Redo",
    ] {
        assert_eq!(parse(name), Err(AccelError::UnknownKeysym(name.into())));
    }
}

#[test]
fn errors_say_what_is_wrong() {
    let text = |a: &str| parse(a).unwrap_err().to_string();
    assert_eq!(
        text("<Bogus>w"),
        "not a GTK accelerator: unknown modifier `<Bogus>`"
    );
    assert_eq!(
        text("<Shift"),
        "not a GTK accelerator: `<Shift` has an unclosed `<`"
    );
    assert_eq!(text("eacute"), "no US-layout key types `eacute`");
    assert_eq!(text("<Meta>x"), "cabbie cannot type `<Meta>`");
    assert_eq!(
        text("<Primary>"),
        "cabbie cannot type `<Primary>`, which names no key"
    );
}

#[test]
fn every_table_name_types_a_named_key() {
    for name in keysyms::names() {
        let place = keysyms::place(&name).unwrap_or_else(|| panic!("{name}"));
        assert!(!crate::roles::is_modifier(place.key), "{name}");
    }
    // Every letter and digit, both cases of the letters.
    for c in 'a'..='z' {
        let lower = parse(&c.to_string()).unwrap();
        let upper = parse(&c.to_ascii_uppercase().to_string()).unwrap();
        assert_eq!(lower, upper);
        assert_eq!(lower, chord(&c.to_ascii_uppercase().to_string()));
    }
    for c in '0'..='9' {
        assert_eq!(parse(&c.to_string()).unwrap(), chord(&c.to_string()));
    }
}

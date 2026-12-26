use super::*;

#[test]
fn table_is_sorted_by_code_without_duplicates() {
    for pair in KEYS.windows(2) {
        assert!(pair[0].1 < pair[1].1, "{:?} then {:?}", pair[0], pair[1]);
    }
    let mut names: Vec<&str> = KEYS.iter().map(|&(n, _)| n).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), KEYS.len(), "duplicate names");
    assert_eq!(Key::all().count(), 514);
}

#[test]
fn names_are_upper_case_and_chord_safe() {
    for &(name, _) in KEYS {
        assert!(!name.is_empty());
        assert!(
            name.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'),
            "{name}"
        );
        assert!(!name.starts_with("KEY_"), "{name}");
    }
}

#[test]
fn kernel_codes_spot_check() {
    let cases = [
        ("ESC", 1),
        ("1", 2),
        ("0", 11),
        ("MINUS", 12),
        ("A", 30),
        ("GRAVE", 41),
        ("COMMA", 51),
        ("DOT", 52),
        ("F1", 59),
        ("KP7", 71),
        ("102ND", 86),
        ("KPENTER", 96),
        ("MUTE", 113),
        ("COFFEE", 152),
        ("F24", 194),
        ("FN", 0x1d0),
        ("BRIGHTNESS_AUTO", 0xf4),
        ("APPSELECT", 0x244),
        ("PERFORMANCE", 0x2bd),
    ];
    for (name, code) in cases {
        let key = Key::from_name(name).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(key.code(), code, "{name}");
        assert_eq!(key.name(), name);
        assert_eq!(Key::from_code(code), Some(key));
    }
}

#[test]
fn constants_match_the_table() {
    let consts = [
        (Key::ESC, "ESC"),
        (Key::BACKSPACE, "BACKSPACE"),
        (Key::TAB, "TAB"),
        (Key::ENTER, "ENTER"),
        (Key::LEFTCTRL, "LEFTCTRL"),
        (Key::LEFTSHIFT, "LEFTSHIFT"),
        (Key::RIGHTSHIFT, "RIGHTSHIFT"),
        (Key::LEFTALT, "LEFTALT"),
        (Key::SPACE, "SPACE"),
        (Key::CAPSLOCK, "CAPSLOCK"),
        (Key::NUMLOCK, "NUMLOCK"),
        (Key::RIGHTCTRL, "RIGHTCTRL"),
        (Key::SYSRQ, "SYSRQ"),
        (Key::RIGHTALT, "RIGHTALT"),
        (Key::LEFTMETA, "LEFTMETA"),
        (Key::RIGHTMETA, "RIGHTMETA"),
        (Key::F15, "F15"),
        (Key::F16, "F16"),
        (Key::PRINT, "PRINT"),
        (Key::FN, "FN"),
        (Key::U, "U"),
    ];
    for (key, name) in consts {
        assert_eq!(key.name(), name);
        assert_eq!(Key::from_name(name), Some(key));
    }
}

#[test]
fn lookup_ignores_ascii_case() {
    let enter = Key::from_name("ENTER").unwrap();
    for spelling in ["enter", "Enter", "eNtEr"] {
        assert_eq!(Key::from_name(spelling), Some(enter));
    }
    assert_eq!(Key::from_name("leftbrace").unwrap().code(), 26);
}

#[test]
fn aliases_resolve_to_canonical_keys() {
    for &(alias, target) in ALIASES {
        let key = Key::from_name(alias).unwrap_or_else(|| panic!("{alias}"));
        assert_eq!(key.name(), target);
    }
    assert_eq!(Key::from_name("screenlock").unwrap().name(), "COFFEE");
    assert_eq!(ALIASES.len(), 9);
}

#[test]
fn unknown_names_and_codes() {
    for name in [
        "", "KEY_A", "KEY_ESC", "Cmd", "ESC ", " ESC", "RESERVED", "MAX", "BTN_LEFT",
    ] {
        assert_eq!(Key::from_name(name), None, "{name:?}");
    }
    for code in [0, 84, 0x2ff, 0x300, u16::MAX] {
        assert_eq!(Key::from_code(code), None, "{code}");
    }
}

#[test]
fn sysrq_and_print_are_two_keys_and_both_parse() {
    // The key labelled Print Screen is KEY_SYSRQ; KEY_PRINT is another
    // key, and a config's `Print` names it.
    assert_eq!(Key::from_name("SYSRQ").map(Key::code), Some(99));
    assert_eq!(Key::from_name("SysRq").map(Key::code), Some(99));
    assert_eq!(Key::from_name("PRINT").map(Key::code), Some(210));
    assert_eq!(Key::from_name("Print").map(Key::code), Some(210));
    assert_eq!(Key::SYSRQ.to_string(), "SYSRQ");
    assert_eq!(Key::PRINT.to_string(), "PRINT");
}

#[test]
fn display_and_debug() {
    assert_eq!(Key::ENTER.to_string(), "ENTER");
    assert_eq!(format!("{:?}", Key::ENTER), "Key(ENTER=28)");
}

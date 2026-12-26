use super::display;

fn shown(chord: &str) -> Option<String> {
    display(chord)
}

/// Every order of `items`.
fn permutations(items: &[&'static str]) -> Vec<Vec<&'static str>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = vec![];
    for i in 0..items.len() {
        let mut rest = items.to_vec();
        let first = rest.remove(i);
        for mut p in permutations(&rest) {
            p.insert(0, first);
            out.push(p);
        }
    }
    out
}

#[test]
fn the_contract_examples() {
    assert_eq!(shown("Shift-Cmd-Z").as_deref(), Some("⇧⌘Z"));
    assert_eq!(shown("Ctrl-W").as_deref(), Some("⌃W"));
    assert_eq!(shown("Cmd-Comma").as_deref(), Some("⌘,"));
    assert_eq!(shown("Cmd-W").as_deref(), Some("⌘W"));
}

#[test]
fn every_order_of_the_modifiers_comes_out_in_mac_order() {
    let mods = ["Cmd", "Option", "Ctrl", "Shift", "Fn"];
    let glyph = |m: &str| match m {
        "Fn" => "fn",
        "Ctrl" => "⌃",
        "Option" => "⌥",
        "Shift" => "⇧",
        "Cmd" => "⌘",
        _ => unreachable!(),
    };
    let canonical = ["Fn", "Ctrl", "Option", "Shift", "Cmd"];
    // Every subset, in every order.
    for mask in 1u32..(1 << mods.len()) {
        let subset: Vec<&str> = mods
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, m)| *m)
            .collect();
        let want: String = canonical
            .iter()
            .filter(|m| subset.contains(m))
            .map(|m| glyph(m))
            .collect::<String>()
            + "K";
        for order in permutations(&subset) {
            let chord = format!("{}-K", order.join("-"));
            assert_eq!(shown(&chord), Some(want.clone()), "{chord}");
        }
    }
}

#[test]
fn left_and_right_forms_show_the_same_glyph() {
    for (role, glyph) in [("Cmd", "⌘"), ("Option", "⌥"), ("Ctrl", "⌃"), ("Shift", "⇧")] {
        for form in [role.to_string(), format!("L{role}"), format!("R{role}")] {
            assert_eq!(
                shown(&format!("{form}-A")),
                Some(format!("{glyph}A")),
                "{form}"
            );
        }
    }
    assert_eq!(shown("RShift-LCmd-Z").as_deref(), Some("⇧⌘Z"));
    assert_eq!(
        shown("LCtrl-ROption-LShift-RCmd-Z").as_deref(),
        Some("⌃⌥⇧⌘Z")
    );
}

#[test]
fn names_ignore_ascii_case() {
    assert_eq!(shown("shift-cmd-z").as_deref(), Some("⇧⌘Z"));
    assert_eq!(shown("SHIFT-CMD-Z").as_deref(), Some("⇧⌘Z"));
    assert_eq!(shown("lcmd-RSHIFT-comma").as_deref(), Some("⇧⌘,"));
    assert_eq!(shown("FN-f1").as_deref(), Some("fnF1"));
    assert_eq!(shown("Cmd-pageup").as_deref(), Some("⌘⇞"));
}

#[test]
fn letters_are_upper_case_and_digits_as_is() {
    for c in 'a'..='z' {
        let up = c.to_ascii_uppercase();
        assert_eq!(shown(&format!("Cmd-{c}")), Some(format!("⌘{up}")));
        assert_eq!(shown(&format!("Cmd-{up}")), Some(format!("⌘{up}")));
    }
    for d in '0'..='9' {
        assert_eq!(shown(&format!("Cmd-{d}")), Some(format!("⌘{d}")));
    }
}

#[test]
fn punctuation_is_the_character() {
    let table = [
        ("MINUS", "-"),
        ("Minus", "-"),
        ("EQUAL", "="),
        ("Equal", "="),
        ("LEFTBRACE", "["),
        ("RIGHTBRACE", "]"),
        ("SEMICOLON", ";"),
        ("APOSTROPHE", "'"),
        ("GRAVE", "`"),
        ("BACKSLASH", "\\"),
        ("COMMA", ","),
        ("Comma", ","),
        ("DOT", "."),
        ("Period", "."),
        ("SLASH", "/"),
        ("Slash", "/"),
    ];
    for (name, want) in table {
        assert_eq!(
            shown(&format!("Cmd-{name}")),
            Some(format!("⌘{want}")),
            "{name}"
        );
    }
}

#[test]
fn named_keys_use_the_mac_symbols() {
    let table = [
        ("ENTER", "↩"),
        ("Enter", "↩"),
        ("Return", "↩"),
        ("KPENTER", "⌤"),
        ("BACKSPACE", "⌫"),
        ("Backspace", "⌫"),
        ("DELETE", "⌦"),
        ("Delete", "⌦"),
        ("TAB", "⇥"),
        ("Tab", "⇥"),
        ("ESC", "⎋"),
        ("Escape", "⎋"),
        ("SPACE", "Space"),
        ("Space", "Space"),
        ("LEFT", "←"),
        ("RIGHT", "→"),
        ("UP", "↑"),
        ("DOWN", "↓"),
        ("HOME", "↖"),
        ("END", "↘"),
        ("PAGEUP", "⇞"),
        ("PageUp", "⇞"),
        ("PAGEDOWN", "⇟"),
        ("PageDown", "⇟"),
        ("CAPSLOCK", "⇪"),
    ];
    for (name, want) in table {
        assert_eq!(
            shown(&format!("Shift-{name}")),
            Some(format!("⇧{want}")),
            "{name}"
        );
        assert_eq!(shown(name), Some(want.to_string()), "bare {name}");
    }
}

#[test]
fn function_keys_are_f_and_their_number() {
    for n in 1..=24 {
        assert_eq!(shown(&format!("F{n}")), Some(format!("F{n}")));
        assert_eq!(shown(&format!("Cmd-f{n}")), Some(format!("⌘F{n}")));
    }
    // Not function keys: shown as cabbie wrote them.
    for name in ["F25", "F0", "F01", "Fx"] {
        assert_eq!(shown(name), Some(name.to_string()), "{name}");
    }
}

#[test]
fn unknown_key_names_are_shown_as_is() {
    for name in [
        "INSERT",
        "KP1",
        "VOLUMEUP",
        "Menu",
        "kpplus",
        "102ND",
        "constructor",
        "__proto__",
        "toString",
    ] {
        assert_eq!(
            shown(&format!("Cmd-{name}")),
            Some(format!("⌘{name}")),
            "{name}"
        );
    }
}

#[test]
fn a_chord_that_does_not_parse_has_no_display() {
    for chord in [
        "",
        "-",
        "Cmd-",
        "-W",
        "Cmd--W",
        "Cmd--",
        "Cmd-Cmd-W",
        "Cmd-LCmd-W",
        "LShift-RShift-W",
        "Fn-Fn-W",
        "Hyper-W",
        "Super-W",
        "Alt-W",
        "Meta-W",
        "RawCtrl-W",
        "LFn-W",
        "L-W",
        "Cmd-W ",
        " Cmd-W",
        "Cmd-Page Up",
        "Cmd+W",
        // A role where the key goes, as the extension's formatter.
        "Cmd",
        "Fn",
        "Shift-Cmd",
        "Cmd-Fn",
        "Cmd-LShift",
        // Names that are not roles, whatever they mean elsewhere.
        "constructor-W",
        "__proto__-W",
        "toString-W",
        "hasOwnProperty-W",
        "Cmd-constructor-W",
    ] {
        assert_eq!(shown(chord), None, "{chord:?}");
    }
}

#[test]
fn a_bare_key_has_no_modifier_glyphs() {
    assert_eq!(shown("W").as_deref(), Some("W"));
    assert_eq!(shown("F11").as_deref(), Some("F11"));
    assert_eq!(shown("Space").as_deref(), Some("Space"));
}

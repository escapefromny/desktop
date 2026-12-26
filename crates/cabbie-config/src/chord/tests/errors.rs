//! Rejected chords: each error's reason and offset.

use super::*;

#[test]
fn a_combo_names_one_form_of_each_role() {
    let cases = [
        (
            "Cmd-RCmd-A",
            4,
            "`Cmd` and `RCmd` are both Cmd; a combo names one of Cmd, LCmd or RCmd",
        ),
        (
            "LCmd-RCmd-A",
            5,
            "`LCmd` and `RCmd` are both Cmd; a combo names one of Cmd, LCmd or RCmd",
        ),
        (
            "Shift-LOption-Option-A",
            14,
            "`LOption` and `Option` are both Option; a combo names one of Option, LOption or ROption",
        ),
        (
            "RShift-Ctrl-LShift-A",
            12,
            "`RShift` and `LShift` are both Shift; a combo names one of Shift, LShift or RShift",
        ),
        (
            "LCtrl-Ctrl-A",
            6,
            "`LCtrl` and `Ctrl` are both Ctrl; a combo names one of Ctrl, LCtrl or RCtrl",
        ),
    ];
    for (text, offset, reason) in cases {
        let e = input_err(text);
        assert_eq!(
            (e.offset, e.to_string().as_str()),
            (offset, reason),
            "{text}"
        );
    }
}

#[test]
fn duplicates_are_rejected_with_offset() {
    let e = input_err("Cmd-Shift-cmd-A");
    assert_eq!(e.offset, 10);
    assert_eq!(e.to_string(), "`cmd` appears twice");
    let e = output_err("Ctrl-Ctrl-C");
    assert_eq!(e.offset, 5);
}

#[test]
fn unknown_names_are_rejected_with_offset() {
    let e = input_err("Cmd-Hyper-A");
    assert_eq!(
        (e.offset, e.to_string().as_str()),
        (4, "unknown modifier `Hyper`")
    );
    let e = input_err("Cmd-Frob");
    assert_eq!(
        (e.offset, e.to_string().as_str()),
        (4, "unknown key `Frob`")
    );
    let e = output_err("Ctrl-KEY_C");
    assert_eq!(e.offset, 5);
    assert_eq!(
        e.to_string(),
        "unknown key `KEY_C`; write key names without `KEY_`, as `C`"
    );
    let e = input_err("A-B");
    assert_eq!(e.offset, 0);
    assert_eq!(
        e.to_string(),
        "`A` is a key; only the last name in a chord is a key"
    );
}

#[test]
fn sides_are_not_interchangeable() {
    let e = input_err("Alt-Tab");
    assert_eq!(e.offset, 0);
    assert!(
        e.to_string()
            .starts_with("`Alt` is an output modifier; the left side uses roles (Cmd, Option")
    );
    for m in ["Super", "AltGr"] {
        assert!(
            input_err(&format!("{m}-A"))
                .to_string()
                .contains("output modifier")
        );
    }
    let e = output_err("Shift-Cmd-T");
    assert_eq!(e.offset, 6);
    assert_eq!(
        e.to_string(),
        "`Cmd` is a role; the right side uses output modifiers (Ctrl, Alt, Shift, Super, AltGr)"
    );
    for r in [
        "Option", "Fn", "LCmd", "LShift", "RCmd", "ROption", "RCtrl", "RShift",
    ] {
        assert!(
            output_err(&format!("{r}-A"))
                .to_string()
                .contains("is a role"),
            "{r}"
        );
    }
    // Ctrl and Shift exist on both sides.
    input("Ctrl-Shift-A");
    output("Ctrl-Shift-A");
}

#[test]
fn a_chord_must_end_with_a_key() {
    let e = input_err("Cmd-Shift");
    assert_eq!(e.offset, 4);
    assert_eq!(
        e.to_string(),
        "`Shift` is a modifier; a chord must end with a key name"
    );
    assert_eq!(input_err("Cmd").offset, 0);
    assert!(
        output_err("Ctrl-Alt")
            .to_string()
            .contains("must end with a key")
    );
    assert!(
        output_err("Cmd")
            .to_string()
            .contains("must end with a key")
    );
}

#[test]
fn empty_and_stray_separators() {
    assert_eq!(input_err("").to_string(), "empty chord");
    for (text, offset) in [
        ("-A", 0),
        ("Cmd--A", 4),
        ("Cmd-", 4),
        ("Cmd-A-", 6),
        ("-", 0),
    ] {
        let e = input_err(text);
        assert_eq!(e.offset, offset, "{text}");
        assert!(e.to_string().contains("stray `-`"), "{text}");
    }
    assert!(
        output_err(" Ctrl-A")
            .to_string()
            .contains("unknown modifier")
    );
}

#[test]
fn parse_key_names_and_hints() {
    assert_eq!(parse_key("capslock"), Ok(Key::CAPSLOCK));
    assert_eq!(
        parse_key("Nope").unwrap_err().to_string(),
        "unknown key `Nope`"
    );
    assert!(
        parse_key("KEY_ESC")
            .unwrap_err()
            .to_string()
            .contains("as `ESC`")
    );
    assert_eq!(
        parse_key("KEY_NOPE").unwrap_err().to_string(),
        "unknown key `KEY_NOPE`"
    );
}

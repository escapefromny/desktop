use super::*;

#[test]
fn rejects_bare_modifiers_and_unmodified_or_shift_only_typing_keys() {
    let none = Modifiers::default();
    let shift_only = Modifiers {
        shift: true,
        ..none
    };
    for key in ["shift", "Super_L", "q", "space", "enter", "tab", "left"] {
        assert_eq!(capture_key(key, none), CaptureResult::Ignore, "{key}");
        assert_eq!(
            capture_key(key, shift_only),
            CaptureResult::Ignore,
            "Shift+{key}"
        );
    }
    assert_eq!(capture_key("escape", none), CaptureResult::Cancel);
    assert_eq!(capture_key("escape", shift_only), CaptureResult::Ignore);
}

#[test]
fn converts_chords_function_keys_xf86_and_shifted_punctuation() {
    let quit = Modifiers {
        control: true,
        alt: true,
        shift: false,
        super_key: true,
    };
    assert_eq!(
        capture_key("q", quit),
        CaptureResult::Captured("<Control><Alt><Super>q".into())
    );
    assert_eq!(
        capture_key("f3", Modifiers::default()),
        CaptureResult::Captured("F3".into())
    );
    assert_eq!(
        capture_key("xf86launcha", Modifiers::default()),
        CaptureResult::Captured("XF86LaunchA".into())
    );
    let ctrl_shift = Modifiers {
        control: true,
        shift: true,
        ..Modifiers::default()
    };
    for (raw, sym) in [
        ("+", "plus"),
        ("!", "exclam"),
        ("@", "at"),
        ("?", "question"),
        ("~", "asciitilde"),
        ("{", "braceleft"),
        ("|", "bar"),
    ] {
        assert_eq!(
            capture_key(raw, ctrl_shift),
            CaptureResult::Captured(format!("<Control><Shift>{sym}"))
        );
    }
    assert_eq!(
        capture_key(
            "escape",
            Modifiers {
                control: true,
                ..Modifiers::default()
            }
        ),
        CaptureResult::Captured("<Control>Escape".into())
    );
}

#[test]
fn captures_gpui_keystroke_with_platform_modifier() {
    let ks = gpui::Keystroke {
        modifiers: gpui::Modifiers {
            control: true,
            alt: true,
            shift: false,
            platform: true,
            function: false,
        },
        key: "h".into(),
        key_char: None,
    };
    assert_eq!(
        capture_gpui_keystroke(&ks),
        CaptureResult::Captured("<Control><Alt><Super>h".into())
    );
}

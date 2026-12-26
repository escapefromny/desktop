use super::*;
use crate::frame::{build, FrameInput};
use crate::menu::Item;

#[test]
fn gtk_accelerators_are_sent_as_they_are() {
    for accel in [
        "<Primary>w",
        "<Primary><Shift>z",
        "<Control>question",
        "F11",
        "<Alt>Page_Up",
        "<Primary>BackSpace",
        "<Super>Left",
        "Delete",
        "<Meta>x",
        "<Primary>plus",
    ] {
        assert_eq!(to_gtk(accel).as_deref(), Some(accel), "{accel}");
    }
}

#[test]
fn surrounding_space_is_trimmed() {
    assert_eq!(to_gtk("  <Primary>w ").as_deref(), Some("<Primary>w"));
    assert_eq!(to_gtk(" Ctrl+W ").as_deref(), Some("<Control>w"));
}

#[test]
fn display_syntax_is_converted() {
    let table = [
        ("Ctrl+Shift+Z", "<Control><Shift>z"),
        ("Ctrl+C", "<Control>c"),
        ("Control+c", "<Control>c"),
        ("Primary+q", "<Control>q"),
        ("Alt+F4", "<Alt>F4"),
        ("Mod1+x", "<Alt>x"),
        ("Super+Left", "<Super>Left"),
        ("Meta+x", "<Meta>x"),
        ("Shift+Delete", "<Shift>Delete"),
        ("Ctrl+Page_Up", "<Control>Page_Up"),
        ("Ctrl+1", "<Control>1"),
        ("Ctrl+Enter", "<Control>Return"),
        ("Ctrl+Space", "<Control>space"),
        ("Ctrl+space", "<Control>space"),
        ("Ctrl+,", "<Control>comma"),
        ("Ctrl+.", "<Control>period"),
        ("Ctrl+/", "<Control>slash"),
        ("Ctrl+-", "<Control>minus"),
        ("Ctrl+=", "<Control>equal"),
        ("Ctrl+?", "<Control>question"),
        ("Ctrl+;", "<Control>semicolon"),
        ("Ctrl+[", "<Control>bracketleft"),
        ("Ctrl+]", "<Control>bracketright"),
        ("Ctrl+\\", "<Control>backslash"),
        ("Ctrl+'", "<Control>apostrophe"),
        ("Ctrl+`", "<Control>grave"),
        ("ctrl+shift+z", "<Control><Shift>z"),
    ];
    for (display, gtk) in table {
        assert_eq!(to_gtk(display).as_deref(), Some(gtk), "{display}");
    }
}

#[test]
fn every_punctuation_keysym_is_named() {
    for (c, name) in [
        ('!', "exclam"),
        ('@', "at"),
        ('#', "numbersign"),
        ('$', "dollar"),
        ('%', "percent"),
        ('^', "asciicircum"),
        ('&', "ampersand"),
        ('*', "asterisk"),
        ('(', "parenleft"),
        (')', "parenright"),
        ('_', "underscore"),
        (':', "colon"),
        ('"', "quotedbl"),
        ('<', "less"),
        ('>', "greater"),
        ('{', "braceleft"),
        ('}', "braceright"),
        ('|', "bar"),
        ('~', "asciitilde"),
    ] {
        assert_eq!(keysym(&c.to_string()).as_deref(), Some(name), "{c}");
    }
    assert_eq!(keysym("§"), None);
}

#[test]
fn unparseable_accelerators_are_not_sent() {
    for accel in [
        "",
        "   ",
        "<Primary>",
        "<Hyper>x",
        "<Primary",
        "Hyper+x",
        "Ctrl+",
        "Ctrl++",
        "+",
        "Ctrl+§",
    ] {
        assert_eq!(to_gtk(accel), None, "{accel:?}");
    }
}

fn leaf(label: &str, accel: &str) -> MenuItem {
    MenuItem {
        label: label.into(),
        item_type: "item".into(),
        accel: accel.into(),
        ..MenuItem::default()
    }
}

fn sub(label: &str, children: Vec<MenuItem>) -> MenuItem {
    MenuItem {
        label: label.into(),
        item_type: "submenu".into(),
        children,
        ..MenuItem::default()
    }
}

#[test]
fn every_accel_is_collected_once_children_included() {
    let items = vec![
        leaf("Close", "<Primary>w"),
        leaf("No key", ""),
        sub(
            "More",
            vec![
                leaf("Redo", "<Primary><Shift>z"),
                sub("Deeper", vec![leaf("Again", "<Primary>w")]),
            ],
        ),
        leaf("Quit", "Ctrl+Q"),
    ];
    assert_eq!(
        accels(&items),
        ["<Primary>w", "<Primary><Shift>z", "Ctrl+Q"]
    );
    assert!(accels(&[]).is_empty());
}

#[test]
fn decorate_sets_glyphs_only_from_a_chord_that_parses() {
    let mut items = vec![
        leaf("Close", "<Primary>w"),
        leaf("Redo", "<Primary><Shift>z"),
        leaf("Empty", "F11"),
        leaf("Bad", "<Primary>b"),
        leaf("Unknown", "<Primary>u"),
        MenuItem {
            accel_display: "stale".into(),
            ..leaf("No key", "")
        },
        sub("More", vec![leaf("Inner", "<Primary>w")]),
    ];
    let chord = |accel: &str| match accel {
        "<Primary>w" => Some("Cmd-W".to_string()),
        "<Primary><Shift>z" => Some("Shift-Cmd-Z".to_string()),
        "F11" => Some(String::new()),
        "<Primary>b" => Some("Hyper-B".to_string()),
        _ => None,
    };
    decorate(&mut items, &chord);
    let shown: Vec<&str> = items.iter().map(|i| i.accel_display.as_str()).collect();
    assert_eq!(shown, ["⌘W", "⇧⌘Z", "", "", "", "", ""]);
    assert_eq!(items[6].children[0].accel_display, "⌘W");
    // accel is never changed.
    assert_eq!(items[1].accel, "<Primary><Shift>z");
}

#[test]
fn accel_display_is_on_the_wire_only_when_set() {
    let mut item = leaf("Close", "<Primary>w");
    assert!(!serde_json::to_string(&item)
        .unwrap()
        .contains("accel_display"));
    item.accel_display = "⌘W".into();
    let json: serde_json::Value = serde_json::to_value(&item).unwrap();
    assert_eq!(json["accel_display"], "⌘W");
    assert_eq!(json["accel"], "<Primary>w");
}

#[test]
fn the_frame_accels_cover_every_menu() {
    let input = FrameInput {
        app_name: "Example".into(),
        menus: vec![Item::submenu(
            "_Tools",
            vec![Item::keys("Frob", "<Primary>j")],
        )],
        ..FrameInput::default()
    };
    let frame = build(&input);
    let all = frame_accels(&frame);
    assert!(all.contains(&"<Primary>j".to_string()), "{all:?}");
    // What each menu renders is in the prefetch.
    for key in frame.keys() {
        let items = frame.render(&format!("{PREFIX}{key}"), &Exported).unwrap();
        for accel in accels(&items) {
            assert!(all.contains(&accel), "{key}: {accel} missing from {all:?}");
        }
    }
}

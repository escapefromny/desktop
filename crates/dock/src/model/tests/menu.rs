//! A tile's menu laid out as rows, entry for entry.
use crate::model::menu::{self, Row};
use crate::protocol::{MenuEntry, ProgramMessage};

fn entries() -> Vec<MenuEntry> {
    let item = |label: &str, sensitive| MenuEntry::Item {
        label: label.into(),
        command: serde_json::json!({"kind": "launch-action", "action": label})
            .as_object()
            .cloned()
            .unwrap_or_default(),
        checked: label == "Keep",
        sensitive,
    };
    vec![
        item("New Window", true),
        MenuEntry::Separator,
        MenuEntry::Title {
            label: "Section\nTitle".into(),
        },
        MenuEntry::Submenu {
            label: "Options".into(),
            items: vec![
                item("Keep", true),
                MenuEntry::Submenu {
                    label: "Deeper".into(),
                    items: vec![item("Inner", false)],
                },
            ],
        },
        MenuEntry::Submenu {
            label: "Empty".into(),
            items: vec![],
        },
    ]
}

#[test]
fn a_menu_opens_one_submenu_in_place() {
    let e = entries();
    let shut = menu::rows(&e, None);
    assert_eq!(shut.len(), 5);
    assert_eq!(menu::height(&shut), 4.0 * menu::ROW + menu::RULE);
    let open = menu::rows(&e, Some(3));
    let deep: Vec<usize> = open.iter().map(|(d, _)| *d).collect();
    assert_eq!(deep, [0, 0, 0, 0, 1, 1, 2, 0]);
    assert!(matches!(
        &open[3].1,
        Row::Submenu {
            open: true,
            index: 3,
            ..
        }
    ));
    assert_eq!(open[5].1, Row::Title("Deeper".into()));
    assert_eq!(menu::tallest(&e), menu::height(&open));
    assert!(
        menu::rows(&e, Some(0)).len() == 5,
        "an item is not a submenu"
    );
    assert_eq!(
        menu::labels(&e),
        [
            "New Window",
            "Section Title",
            "Options",
            "Empty",
            "Keep",
            "Deeper",
            "Inner"
        ]
    );
    let picked = menu::picked("app:a", &open[4].1);
    assert!(matches!(picked, Some(ProgramMessage::Command { ref key, .. }) if key == "app:a"));
    assert_eq!(menu::picked("app:a", &open[6].1), None, "not sensitive");
    assert_eq!(menu::picked("app:a", &open[1].1), None);
    assert_eq!(menu::label(&"x".repeat(500)).chars().count(), 201);
    assert_eq!(menu::height(&menu::rows(&[], None)), 0.0);
}

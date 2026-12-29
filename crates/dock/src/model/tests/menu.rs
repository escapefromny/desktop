//! A tile's menu laid out as rows, entry for entry.
use efnyui::menu::rows::{Mark, Source};

use crate::model::menu::{self, Row, Say};
use crate::protocol::MenuEntry;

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

fn command(action: &str) -> Say {
    let said = serde_json::json!({"kind": "launch-action", "action": action});
    Say(said.as_object().cloned().unwrap())
}

#[test]
fn every_entry_is_a_row_and_submenus_have_theirs() {
    let item = |label: &str, mark, act| Row::Item {
        label: label.into(),
        keys: String::new(),
        mark,
        act,
    };
    let sub = |label: &str, rows| Row::Submenu {
        label: label.into(),
        source: Source::Rows(rows),
    };
    let inner = item("Inner", Mark::None, None);
    let want = [
        item("New Window", Mark::None, Some(command("New Window"))),
        Row::Separator,
        Row::Info {
            label: "Section Title".into(),
            value: String::new(),
        },
        sub(
            "Options",
            vec![
                item("Keep", Mark::Check, Some(command("Keep"))),
                sub("Deeper", vec![inner]),
            ],
        ),
        Row::note("Empty"),
    ];
    let rows = menu::rows(&entries());
    assert_eq!(rows, want);
    let live: Vec<bool> = rows.iter().map(Row::live).collect();
    assert_eq!(
        live,
        [true, false, false, true, false],
        "what is no entry of its own is not chosen"
    );
    assert!(menu::rows(&[]).is_empty());
}

#[test]
fn a_label_is_one_line_and_no_longer_than_any_use() {
    assert_eq!(menu::label("a\nb\tc"), "a b c");
    assert_eq!(menu::label(&"x".repeat(500)).chars().count(), 201);
}

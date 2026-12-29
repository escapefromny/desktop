//! A tile's menu, entry for entry as the extension's `menu-model` makes it.
use serde_json::{Map, Value, json};

use super::DecodeError;
use super::fields::At;

#[derive(Clone, Debug, PartialEq)]
pub enum MenuEntry {
    /// `command` is the host's, sent back as it is when the item is picked.
    Item {
        label: String,
        command: Map<String, Value>,
        checked: bool,
        sensitive: bool,
    },
    Separator,
    /// A section's title: never picked.
    Title {
        label: String,
    },
    /// Opens beside its row.
    Submenu {
        label: String,
        items: Vec<MenuEntry>,
    },
}

#[derive(Clone, Copy)]
enum Kind {
    Item,
    Separator,
    Title,
    Submenu,
}

const KINDS: [(&str, Kind); 4] = [
    ("item", Kind::Item),
    ("separator", Kind::Separator),
    ("title", Kind::Title),
    ("submenu", Kind::Submenu),
];

impl MenuEntry {
    pub(crate) fn decode(at: At<'_>) -> Result<MenuEntry, DecodeError> {
        let o = at.obj()?;
        Ok(match o.choice("kind", &KINDS)? {
            Kind::Item => MenuEntry::Item {
                label: o.str("label")?,
                command: o.command("command")?,
                checked: o.bool("checked")?,
                sensitive: o.bool("sensitive")?,
            },
            Kind::Separator => MenuEntry::Separator,
            Kind::Title => MenuEntry::Title {
                label: o.str("label")?,
            },
            Kind::Submenu => MenuEntry::Submenu {
                label: o.str("label")?,
                items: o.list("items", MenuEntry::decode)?,
            },
        })
    }

    pub(crate) fn encode(&self) -> Value {
        match self {
            MenuEntry::Item {
                label,
                command,
                checked,
                sensitive,
            } => {
                json!({"kind": "item", "label": label, "command": command, "checked": checked, "sensitive": sensitive})
            }
            MenuEntry::Separator => json!({"kind": "separator"}),
            MenuEntry::Title { label } => json!({"kind": "title", "label": label}),
            MenuEntry::Submenu { label, items } => {
                json!({"kind": "submenu", "label": label, "items": items.iter().map(MenuEntry::encode).collect::<Vec<_>>()})
            }
        }
    }
}

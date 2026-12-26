//! What a stack, or a folder inside an open one, holds.
use serde_json::{Value, json};

use super::DecodeError;
use super::fields::{At, Obj};

type Result<T> = std::result::Result<T, DecodeError>;

/// How a stack opens. `List` opens as a grid until there is a list view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Fan,
    Grid,
    List,
}

/// What a stack's tile shows: the folder, or a pile of its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    Folder,
    Stack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Folder,
    Applications,
}

/// What a click on an item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// The host opens it (`open-item`).
    Open,
    /// A folder: the fan has the host show it, the grid opens it in place
    /// (`enter-folder`).
    Folder,
    /// A broken link: nothing.
    Nothing,
}

pub(crate) const VIEWS: [(&str, View); 3] = [
    ("fan", View::Fan),
    ("grid", View::Grid),
    ("list", View::List),
];
pub(crate) const DISPLAYS: [(&str, Display); 2] =
    [("folder", Display::Folder), ("stack", Display::Stack)];
const KINDS: [(&str, PageKind); 2] = [
    ("folder", PageKind::Folder),
    ("applications", PageKind::Applications),
];
const DOES: [(&str, Does); 3] = [
    ("open", Does::Open),
    ("folder", Does::Folder),
    ("nothing", Does::Nothing),
];

/// The name `table` gives `value`.
pub(crate) fn name_of<T: Copy + PartialEq>(table: &[(&'static str, T)], value: T) -> &'static str {
    table
        .iter()
        .find(|(_, v)| *v == value)
        .map_or("", |(name, _)| name)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The app's id or the file's URI; what `open-item` and `enter-folder`
    /// send back.
    pub id: String,
    pub label: String,
    /// An icon or thumbnail file's path.
    pub icon: String,
    pub does: Does,
    /// Normalize the icon (not for a thumbnail).
    pub fit: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The stack's tile key.
    pub key: String,
    pub title: String,
    /// The folder's URI; `None` for the Applications stack.
    pub uri: Option<String>,
    pub kind: PageKind,
    /// The folder is there, so it can be opened in Files.
    pub usable: bool,
    /// Shown instead of items ("Loading…", "Empty", why it cannot be read).
    pub note: Option<String>,
    /// How many items there are in all; `items` may be fewer.
    pub total: u32,
    pub items: Vec<Item>,
}

impl Item {
    fn decode(at: At<'_>) -> Result<Item> {
        let o = at.obj()?;
        Ok(Item {
            id: o.key("id")?,
            label: o.str("label")?,
            icon: o.str("icon")?,
            does: o.choice("does", &DOES)?,
            fit: o.bool("fit")?,
        })
    }

    fn encode(&self) -> Value {
        json!({"id": self.id, "label": self.label, "icon": self.icon, "does": name_of(&DOES, self.does), "fit": self.fit})
    }
}

impl Page {
    /// About how much memory the page holds, in bytes: its text and its
    /// items (the allocator's rounding adds up to half again to a page of
    /// thousands of tiny items).
    pub fn bytes(&self) -> usize {
        let item = |i: &Item| size_of::<Item>() + i.id.len() + i.label.len() + i.icon.len();
        size_of::<Page>()
            + self.key.len()
            + self.title.len()
            + self.uri.as_ref().map_or(0, String::len)
            + self.note.as_ref().map_or(0, String::len)
            + self.items.iter().map(item).sum::<usize>()
    }

    pub(crate) fn decode(o: &Obj<'_>) -> Result<Page> {
        let page = Page {
            key: o.key("key")?,
            title: o.str("title")?,
            uri: o.nullable_str("uri")?,
            kind: o.choice("kind", &KINDS)?,
            usable: o.bool("usable")?,
            note: o.nullable_str("note")?,
            total: o.uint("total", 0, u32::MAX)?,
            items: o.list("items", Item::decode)?,
        };
        if (page.total as usize) < page.items.len() {
            return Err(DecodeError::field(
                o.at("total"),
                "expected at least as many as the items listed",
            ));
        }
        Ok(page)
    }

    pub(crate) fn encode(&self) -> Value {
        json!({
            "key": self.key, "title": self.title, "uri": self.uri, "kind": name_of(&KINDS, self.kind),
            "usable": self.usable, "note": self.note, "total": self.total,
            "items": self.items.iter().map(Item::encode).collect::<Vec<_>>(),
        })
    }
}

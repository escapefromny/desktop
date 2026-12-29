//! A tile's menu as rows, entry for entry as the host sent it.
use efnyui::menu::head::NoHead;
use efnyui::menu::rows::{Acts, Mark, Source};
use serde_json::{Map, Value};

use crate::log;
use crate::protocol::MenuEntry;

/// The longest label shown, in characters; longer ones are cut.
const LABEL_CHARS: usize = 200;
/// More entries than any screen shows a row for, submenus' included; past
/// this a menu is cut (logged once), so that its layout and the labels
/// measured for its width are bounded on the UI thread.
pub const MAX_ENTRIES: usize = 500;

/// What choosing an item says to the host: its command, as it came.
#[derive(Clone, Debug, PartialEq)]
pub struct Say(pub Map<String, Value>);

impl Acts for Say {
    type Head = NoHead;
    type Art = ();
}

pub type Row = efnyui::menu::rows::Row<Say>;

/// How many entries `entries` holds, those inside submenus too.
fn count(entries: &[MenuEntry]) -> usize {
    entries
        .iter()
        .map(|e| match e {
            MenuEntry::Submenu { items, .. } => 1 + count(items),
            _ => 1,
        })
        .sum()
}

/// The first `left` entries of `entries` in the order they are read, a
/// submenu before what it holds; takes what it keeps from `left`.
fn cut(entries: &[MenuEntry], left: &mut usize) -> Vec<MenuEntry> {
    let mut out = vec![];
    for e in entries {
        if *left == 0 {
            break;
        }
        *left -= 1;
        out.push(match e {
            MenuEntry::Submenu { label, items } => MenuEntry::Submenu {
                label: label.clone(),
                items: cut(items, left),
            },
            other => other.clone(),
        });
    }
    out
}

/// `entries` as the dock shows them: the first [`MAX_ENTRIES`] of them.
pub fn kept(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let n = count(&entries);
    if n <= MAX_ENTRIES {
        return entries;
    }
    log::once(
        "menu entries",
        format_args!("a menu of {n} entries: the dock shows the first {MAX_ENTRIES}"),
    );
    let mut left = MAX_ENTRIES;
    cut(&entries, &mut left)
}

/// A label as one line.
pub fn label(text: &str) -> String {
    let one: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match one.char_indices().nth(LABEL_CHARS) {
        Some((cut, _)) => format!("{}…", &one[..cut]),
        None => one,
    }
}

/// The rows of `entries`, submenus with theirs.
pub fn rows(entries: &[MenuEntry]) -> Vec<Row> {
    let row = |e: &MenuEntry| match e {
        MenuEntry::Item {
            label: l,
            command,
            checked,
            sensitive,
        } => Row::Item {
            label: label(l),
            keys: String::new(),
            mark: if *checked { Mark::Check } else { Mark::None },
            act: sensitive.then(|| Say(command.clone())),
        },
        MenuEntry::Separator => Row::Separator,
        MenuEntry::Title { label: l } => Row::Info {
            label: label(l),
            value: String::new(),
        },
        // Nothing to open.
        MenuEntry::Submenu { label: l, items } if items.is_empty() => Row::note(&label(l)),
        MenuEntry::Submenu { label: l, items } => Row::Submenu {
            label: label(l),
            source: Source::Rows(rows(items)),
        },
    };
    entries.iter().map(row).collect()
}

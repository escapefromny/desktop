//! A tile's menu as rows, entry for entry as the host sent it. A submenu
//! opens in place (the shell's Options does), one at a time; one inside it
//! shows its items under its name.
use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::log;
use crate::protocol::{MenuEntry, ProgramMessage};

/// A row's height, and a separator's.
pub const ROW: f64 = 26.0;
pub const RULE: f64 = 9.0;
/// Around the rows: padding and border.
pub const FRAME: f64 = 6.0;
/// The longest label shown, in characters; longer ones are cut.
const LABEL_CHARS: usize = 200;
/// More entries than any screen shows a row for, submenus' included; past
/// this a menu is cut (logged once), so that its layout and the labels
/// measured for its width are bounded on the UI thread.
pub const MAX_ENTRIES: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Item {
        label: String,
        command: Map<String, Value>,
        checked: bool,
        sensitive: bool,
    },
    Separator,
    Title(String),
    /// A top-level submenu's name: pressing it opens or shuts it.
    Submenu {
        label: String,
        index: usize,
        open: bool,
    },
}

/// A row and how deep it is (0 for the menu itself).
pub type Placed = (usize, Row);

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

fn push(rows: &mut Vec<Placed>, entries: &[MenuEntry], depth: usize, open: Option<usize>) {
    for (i, e) in entries.iter().enumerate() {
        match e {
            MenuEntry::Item {
                label: l,
                command,
                checked,
                sensitive,
            } => rows.push((
                depth,
                Row::Item {
                    label: label(l),
                    command: command.clone(),
                    checked: *checked,
                    sensitive: *sensitive,
                },
            )),
            MenuEntry::Separator => rows.push((depth, Row::Separator)),
            MenuEntry::Title { label: l } => rows.push((depth, Row::Title(label(l)))),
            MenuEntry::Submenu { label: l, items } if depth == 0 => {
                let is_open = open == Some(i);
                rows.push((
                    0,
                    Row::Submenu {
                        label: label(l),
                        index: i,
                        open: is_open,
                    },
                ));
                if is_open {
                    push(rows, items, 1, None);
                }
            }
            MenuEntry::Submenu { label: l, items } => {
                rows.push((depth, Row::Title(label(l))));
                push(rows, items, depth + 1, None);
            }
        }
    }
}

/// The rows of `entries` with submenu `open` (an index into them) open.
pub fn rows(entries: &[MenuEntry], open: Option<usize>) -> Vec<Placed> {
    let mut rows = vec![];
    push(&mut rows, entries, 0, open);
    rows
}

/// The rows' height, without the frame.
pub fn height(rows: &[Placed]) -> f64 {
    rows.iter()
        .map(|(_, r)| if *r == Row::Separator { RULE } else { ROW })
        .sum()
}

/// The height of `entries`' rows at `depth`, without building them (as
/// [`rows`] places them, with no submenu open).
fn rows_height(entries: &[MenuEntry], depth: usize) -> f64 {
    entries
        .iter()
        .map(|e| match e {
            MenuEntry::Separator => RULE,
            MenuEntry::Submenu { items, .. } if depth > 0 => ROW + rows_height(items, depth + 1),
            _ => ROW,
        })
        .sum()
}

/// The tallest the menu gets: with its tallest submenu open. Linear in the
/// entries, however many submenus they have.
pub fn tallest(entries: &[MenuEntry]) -> f64 {
    let open = entries.iter().filter_map(|e| match e {
        MenuEntry::Submenu { items, .. } => Some(rows_height(items, 1)),
        _ => None,
    });
    rows_height(entries, 0) + open.fold(0.0, f64::max)
}

/// A label's text, if `e` has one.
fn text_of(e: &MenuEntry) -> Option<&str> {
    match e {
        MenuEntry::Item { label, .. }
        | MenuEntry::Title { label }
        | MenuEntry::Submenu { label, .. } => Some(label),
        MenuEntry::Separator => None,
    }
}

/// The labels as shown, each once, in the order they come.
#[derive(Default)]
struct Labels {
    seen: HashSet<String>,
    all: Vec<String>,
}

impl Labels {
    fn add(&mut self, e: &MenuEntry) {
        if let Some(text) = text_of(e) {
            let shown = label(text);
            if self.seen.insert(shown.clone()) {
                self.all.push(shown);
            }
        }
    }

    /// `entries` and everything inside them.
    fn add_all(&mut self, entries: &[MenuEntry]) {
        for e in entries {
            self.add(e);
            if let MenuEntry::Submenu { items, .. } = e {
                self.add_all(items);
            }
        }
    }
}

/// Every label any row can show, for the menu's width: the closed menu's,
/// then each submenu's as it opens, each once. Linear in the entries.
pub fn labels(entries: &[MenuEntry]) -> Vec<String> {
    let mut labels = Labels::default();
    entries.iter().for_each(|e| labels.add(e));
    for e in entries {
        if let MenuEntry::Submenu { items, .. } = e {
            labels.add_all(items);
        }
    }
    labels.all
}

/// What picking `row` of the menu for `key` says to the host: only a
/// sensitive item says anything.
pub fn picked(key: &str, row: &Row) -> Option<ProgramMessage> {
    match row {
        Row::Item {
            command,
            sensitive: true,
            ..
        } => Some(ProgramMessage::Command {
            key: key.to_string(),
            command: command.clone(),
        }),
        _ => None,
    }
}

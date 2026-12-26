//! Putting the keys on a draft's menu items, and the summary `snake dump`
//! prints of where they came from.

use std::fmt::Write as _;

use super::build::target_text;
use super::{ActionRef, AppKeys};
use crate::harvest::dump::esc;
use crate::harvest::model::{AccelFrom, MenuEntry, MenuItemDraft};
use crate::layout::table::TABLE;

/// Sets every item's `accel` and `accel_from` from `keys` (an item's
/// `accel` attribute as harvested is its own claim), and `shortcut_title`
/// to the title of a dialog item naming its action with no accelerator
/// (its key is set at runtime). Items are only annotated, never added or
/// removed. Returns why items a source gave a key show none, once each.
pub(crate) fn annotate(entries: &mut [MenuEntry], keys: &AppKeys) -> Vec<String> {
    let mut notes = vec![];
    walk(entries, keys, &mut notes);
    notes
}

fn walk(entries: &mut [MenuEntry], keys: &AppKeys, notes: &mut Vec<String>) {
    for entry in entries {
        match entry {
            MenuEntry::Item(it) => {
                if let Some(note) = item(it, keys).filter(|n| !notes.contains(n)) {
                    notes.push(note);
                }
            }
            MenuEntry::Section(g) | MenuEntry::Submenu(g) => walk(&mut g.entries, keys, notes),
        }
    }
}

fn item(it: &mut MenuItemDraft, keys: &AppKeys) -> Option<String> {
    let own = it
        .accel
        .take()
        .filter(|_| it.accel_from == Some(AccelFrom::MenuAttribute));
    it.accel_from = None;
    let action = it.action.clone()?;
    let target = it.target.as_ref().map(target_text);
    let label = it
        .label
        .as_ref()
        .map(|l| l.text.clone())
        .unwrap_or_default();
    let names = if target.is_none() {
        synonyms(&action)
    } else {
        vec![]
    };
    let mut titles: Vec<&str> = vec![label.as_str()];
    titles.extend(names);
    let at = ActionRef::new(&action, target.as_deref());
    it.shortcut_title = keys.runtime_title(&action).map(str::to_string);
    match keys.key(&at, &titles, own.as_deref()) {
        Some(key) => {
            it.accel = Some(key.accel);
            it.accel_from = Some(key.from);
            None
        }
        None => keys
            .why_none(&at, &titles, own.as_deref())
            .map(|why| format!("{label:?} {why}")),
    }
}

/// The shortcuts-dialog titles the layout table (L1) gives the command
/// `action` is: Papers' `doc.print` item is "Print…" in its menu and
/// "Print Current Document" in its dialog.
pub(crate) fn synonyms(action: &str) -> Vec<&'static str> {
    TABLE
        .iter()
        .filter(|e| e.names(action))
        .flat_map(|e| e.titles.iter().copied())
        .collect()
}

/// Where the app's keys came from, for `snake dump`: the table used (or
/// why none), the actions whose key exists only at runtime, and every
/// conflict given up. Text from the app's files is escaped as the dump
/// escapes labels.
pub(crate) fn summary(keys: &AppKeys, table: &str, items: &[String]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "Accelerator table: {}", esc(table));
    for (at, accel) in keys.table_keys() {
        let _ = writeln!(s, "  {} = {accel}", esc(&at.describe()));
    }
    let runtime = keys.runtime_actions();
    if !runtime.is_empty() {
        let _ = writeln!(
            s,
            "Keys set at runtime (named in the shortcuts dialog with no accelerator): {}",
            runtime.len()
        );
        for (action, title) in runtime {
            let _ = writeln!(s, "  {} \"{}\"", esc(action), esc(title));
        }
    }
    let notes: Vec<&String> = keys.notes().iter().chain(items).collect();
    if !notes.is_empty() {
        let _ = writeln!(s, "Accelerator conflicts (no key shown): {}", notes.len());
        for note in notes {
            let _ = writeln!(s, "  {}", esc(note));
        }
    }
    s
}

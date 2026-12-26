//! The generic layout table (L1): standard commands a GTK4 window offers
//! but its own menu does not show, placed into File, Edit, View, Window and
//! Help as source menus for the frame (K1).
//!
//! Inputs are plain data so this stays pure: the action names AT-SPI lists
//! on the window (A1; presence means enabled, F2), the shortcuts-dialog
//! items (H1), and the app's own harvested menus, already placed, which L1
//! never duplicates. The output goes into `FrameInput::layout`: the frame
//! merges it after the app's own menus, so the app's items win wherever
//! both name a command, and does not count it when it detects the roles of
//! the app's menus.
//!
//! It is an allowlist ([`table::TABLE`]): only commands named there are
//! placed, and names on the deny list ([`table::denied`]) never are, even if
//! a pattern matches. Every item is the table's English label with sources
//! in plan order (the AT-SPI action, then the keystroke), except Cut and
//! Copy, which keep the keystroke first (P0.6: GTK lists them with nothing
//! selected). Keystrokes come from a shortcut whose title means the
//! command, else from the table's standard one. Only the shortcut's is the
//! app's own accelerator, shown on an item run by its action; the
//! standard one is a fallback source only, shown when it runs the item
//! (design R2-1). A command with no listed
//! action is placed keystroke-only when a shortcut title names it and
//! gives an accelerator; a standard accelerator alone never places one,
//! and none is placed for a command whose frame baseline is a shell builtin
//! (Fullscreen: the builtin keeps live state and its own fallback).
//! Action-name shortcuts outside `app.` count as listed actions (Papers'
//! `win.open`), since the app binds them; `app.` actions are exported on
//! D-Bus and belong to the name table (S1).
//!
//! # How much L1 places (the plan's open question)
//!
//! L1 places the cross-app standard commands only: new, open, save, print,
//! close; undo, redo, clipboard, select all, find, emoji; zoom and
//! fullscreen; tab navigation and moves; shortcuts, help and about. Nothing
//! stateful (`settings.*` toggles have no state through AT-SPI), nothing
//! parameterized, nothing app-specific (image navigation, presentation
//! mode, encodings), nothing destructive or selection-dependent. An app
//! whose menus need more than that, or whose shortcuts bind standard titles
//! to unusual keys, is better served by a curated menu. Per spike app (see
//! `tests/apps.rs`), with no harvested menu:
//!
//! - Text Editor (frame 35 + text widget): New Document, New Window, Open,
//!   Save, Save As, Print, Close Tab, Close Window; Undo, Redo, Cut, Copy,
//!   Paste, Select All, Find, Find and Replace, Emoji & Symbols,
//!   Preferences; Zoom In, Zoom Out, Actual Size, Fullscreen; Next and
//!   Previous Tab (from shortcut titles), Move Tab Left/Right/to New Window;
//!   Help. Not Keyboard Shortcuts: it lists no such action, and that
//!   command is placed only with its action (R2-2).
//! - Loupe (frame + `LpImageWindow` child): Open, About, Close Window
//!   (`window.close`), plus keystroke-only Zoom In, Zoom Out, Actual Size
//!   (its Original Scale, `<Ctrl>1`) and Save As; Print once an
//!   image is open. Never `win.delete` or `win.trash`. Save As only works
//!   in Loupe's edit view: a case for a curated menu.
//! - Papers (frame): Open, Fullscreen, Close Window, plus keystroke-only
//!   Print, Copy, Select All, Find, Zoom In, Zoom Out, Actual Size; with a
//!   document, Print and Save As run `doc.print` and `doc.save-as`.
//! - Files with a selection: none of its `view.*` file operations.
//!
//! When the app's own menu has a command (same action, canonical key,
//! label, shortcut title or accelerator), L1 leaves it to that menu.
//!
//! An accelerator that the frame would read as another standard command's
//! key is dropped from the item, since the frame matches non-standard
//! actions by keystroke and would file the item in that command's place;
//! unless an item with that command's action is in the frame anyway (the
//! app's or L1's), which holds the place. So Text Editor's Close Tab keeps
//! `<Primary>w` (its Close Document), and the frame shows that key on it,
//! not on Close Window, which `window.close` holds (L1-2).
//!
//! The item list is a snapshot of the action list; it is cheap, so callers
//! rebuild it when a menu opens, together with the enabled state.

pub(crate) mod accel;
pub(crate) mod table;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashSet;
use std::sync::Arc;

use crate::accels::{ActionRef, AppKeys};
use crate::frame::keys::{
    action_key, baseline_of, dedupe_key, dedupe_match, item_action_key, normalize_accel, normalize_label,
    shown_keystroke, Baseline, Strength,
};
use crate::frame::roles::{Role, MERGE_ROLES};
use crate::menu::{Item, Kind, Source};
use table::{Entry, TABLE};

/// An action AT-SPI lists on the window, and the node it was listed on
/// (the frame, a child such as Loupe's `LpImageWindow`, or the focused text
/// widget), when the caller knows it. Only used for provenance: A1 resolves
/// a name to its node when it activates the action.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WindowAction {
    pub(crate) name: String,
    pub(crate) node: Option<String>,
}

/// A shortcuts-dialog item: a title and an accelerator or an action name
/// (P0.4: usually one or the other; Papers has an item with both).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shortcut {
    pub(crate) title: String,
    pub(crate) accel: Option<String>,
    pub(crate) action: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LayoutInput {
    pub(crate) actions: Vec<WindowAction>,
    pub(crate) shortcuts: Vec<Shortcut>,
    /// The app's own menus as the frame will get them (submenus, nested).
    pub(crate) placed: Vec<Item>,
    /// The app's accelerators (`crate::accels`); None: from `shortcuts`
    /// alone.
    pub(crate) keys: Option<Arc<AppKeys>>,
}

/// The frame-ready source menus: one submenu per role that got items, in
/// File, Edit, View, Window, Help order, labelled with the English role
/// name so the frame merges each into its own menu.
pub(crate) fn place(input: &LayoutInput) -> Vec<Item> {
    let known = known_actions(input);
    let placed = Placed::of(&input.placed);
    let keys = input.keys.clone().unwrap_or_else(|| Arc::new(AppKeys::from_shortcuts(&input.shortcuts)));
    let mut built: Vec<(&Entry, Item, Option<Keys>)> = vec![];
    for entry in TABLE {
        let Some((item, misread)) = build(entry, &known, &keys) else { continue };
        // Entries name distinct commands (tests/table.rs), so the only
        // duplicates to avoid are the app's own items.
        if placed.has(entry, &item) {
            continue;
        }
        built.push((entry, item, misread));
    }
    // Commands whose place in the frame an action match holds.
    let mut held = placed.by_action.clone();
    held.extend(built.iter().filter_map(|(_, item, _)| by_action(item)));
    let mut by_role: Vec<(Role, Item)> = vec![];
    for (entry, mut item, misread) in built {
        if let Some(keys) = misread {
            let read_as = dedupe_match(&with_keys(item.clone(), &keys, false));
            if read_as.is_some_and(|(key, _)| held.contains(key)) {
                item = with_keys(item, &keys, entry.keys_first);
            }
        }
        by_role.push((entry.role, item));
    }
    MERGE_ROLES
        .into_iter()
        .filter_map(|role| {
            let items: Vec<Item> = by_role.iter().filter(|(r, _)| *r == role).map(|(_, i)| i.clone()).collect();
            (!items.is_empty()).then(|| Item::submenu(role.english(), items).with_provenance("layout"))
        })
        .collect()
}

/// Listed actions first (first node wins), then non-`app.` action names
/// from the shortcuts, with where each came from.
fn known_actions(input: &LayoutInput) -> Vec<(String, String)> {
    let mut known: Vec<(String, String)> = vec![];
    let listed = input.actions.iter().map(|a| {
        let from = a.node.as_ref().map_or("layout:atspi".into(), |n| format!("layout:atspi@{n}"));
        (a.name.as_str(), from)
    });
    let bound = input
        .shortcuts
        .iter()
        .filter_map(|s| s.action.as_deref())
        .filter(|a| !a.starts_with("app."))
        .map(|a| (a, "layout:shortcut".to_string()));
    for (name, from) in listed.chain(bound) {
        if !name.is_empty() && !known.iter().any(|(n, _)| n == name) {
            known.push((name.to_string(), from));
        }
    }
    known
}

/// The frame's canonical key for `entry`, by its first action pattern.
fn entry_key(entry: &Entry) -> Option<&'static str> {
    entry.actions.first().and_then(|p| action_key(p.strip_prefix("*.").unwrap_or(p)))
}

/// The canonical key `item` holds by its action, if any.
fn by_action(item: &Item) -> Option<&'static str> {
    dedupe_match(item).and_then(|(key, strength)| (strength == Strength::Action).then_some(key))
}

/// A keystroke for an item, and whether it is the app's own accelerator
/// (from its shortcuts dialog) rather than the table's standard one.
#[derive(Clone)]
struct Keys {
    accel: String,
    own: bool,
}

/// `item` run by `keys` too, before or after its other sources, and
/// showing it when it is the app's own accelerator.
fn with_keys(mut item: Item, keys: &Keys, first: bool) -> Item {
    let source = Source::Keys { accel: keys.accel.clone() };
    if first {
        item.sources.insert(0, source);
    } else {
        item.sources.push(source);
    }
    if keys.own {
        item.accel = keys.accel.clone();
    }
    item
}

/// The entry's item, or None when neither an action nor a shortcut title
/// names it; with the accelerator dropped because the frame would read it
/// as another command, if any.
fn build(entry: &Entry, known: &[(String, String)], keys: &AppKeys) -> Option<(Item, Option<Keys>)> {
    let action = table::titled_close_action(entry, known, keys).or_else(|| {
        entry.actions.iter().find_map(|p| known.iter().find(|(name, _)| table::matches(p, name) && entry.names(name)))
    });
    // The app's own key for the command: by its action from any source,
    // else from a dialog title naming the command.
    let titled = match action {
        Some((name, _)) => keys.key(&ActionRef::plain(name), entry.titles, None).map(|k| k.accel),
        None => keys.titled(entry.titles),
    };
    let titled = titled.map(|accel| Keys { accel, own: true });
    let standard = || accel::canonical(entry.accel).map(|accel| Keys { accel, own: false });
    let (mut item, keys) = match action {
        Some((name, from)) if entry.action_only => {
            let item = Item::item(entry.label).with_provenance(from);
            let own = titled.map(|k| k.accel).unwrap_or_default();
            return Some((item.with_source(Source::AtspiAction { name: name.clone() }).with_accel(&own), None));
        }
        None if entry.action_only => return None,
        Some((name, from)) => {
            let item = Item::item(entry.label).with_provenance(from);
            (item.with_source(Source::AtspiAction { name: name.clone() }), titled.or_else(standard))
        }
        // A builtin baseline (Fullscreen) has live state and a fallback of
        // its own that a keystroke would lose (L1-3).
        None if entry_key(entry).map(baseline_of) == Some(Baseline::Builtin) => return None,
        None => (Item::item(entry.label).with_provenance("layout:keys"), Some(titled?)),
    };
    if let Some(keys) = &keys {
        item = with_keys(item, keys, entry.keys_first);
    }
    // The frame matches an item to a standard command by its keystroke when
    // its action does not name one; an accelerator that means another
    // command there (Text Editor's Close Document is <Primary>w, the Close
    // Window key) would move the item into that command's place. Drop it.
    let meant = item.action_name().map_or(entry_key(entry), |_| item_action_key(&item));
    let mut misread = None;
    if dedupe_key(&item) != meant {
        item.sources.retain(|s| !matches!(s, Source::Keys { .. }));
        misread = keys;
        item.accel.clear();
    }
    (!item.sources.is_empty()).then_some((item, misread))
}

/// What the app's own menus already hold.
#[derive(Default)]
struct Placed {
    actions: HashSet<String>,
    keys: HashSet<&'static str>,
    /// Commands an item holds by its action.
    by_action: HashSet<&'static str>,
    labels: HashSet<String>,
    accels: Vec<(Vec<&'static str>, String)>,
}

impl Placed {
    fn of(menus: &[Item]) -> Self {
        let mut placed = Placed::default();
        placed.add(menus);
        placed
    }

    fn add(&mut self, items: &[Item]) {
        for item in items {
            if item.kind == Kind::Submenu {
                self.add(&item.children);
            }
            if !item.is_leaf() {
                continue;
            }
            if let Some(action) = item.action_name() {
                self.actions.insert(action.to_string());
            }
            self.keys.extend(dedupe_key(item));
            self.by_action.extend(by_action(item));
            self.labels.insert(normalize_label(&item.label));
            let shown = [item.accel.as_str(), item.keystroke().unwrap_or("")];
            self.accels.extend(shown.into_iter().filter_map(normalize_accel));
        }
    }

    /// Whether the app's menus already have the command `item` stands for.
    fn has(&self, entry: &Entry, item: &Item) -> bool {
        item.action_name().is_some_and(|a| self.actions.contains(a))
            || dedupe_key(item).is_some_and(|k| self.keys.contains(k))
            || self.labels.contains(&normalize_label(entry.label))
            || entry.titles.iter().any(|t| self.labels.contains(*t))
            || shown_keystroke(item).and_then(normalize_accel).is_some_and(|a| self.accels.contains(&a))
    }
}

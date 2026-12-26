//! A GTK4 harvest (H1) as resolution step 4 uses it: the app's main menu
//! from its own `.ui` files as source menus, the action names its `.ui`
//! files and shortcuts dialog know, and the shortcuts for L1.
//!
//! Which `<menu>`s are the app's own: those its `.ui` shows from a menu
//! bar or from a menu button in a header or action bar (the harvest marks
//! them, `harvest::attach`), and those named like a main menu
//! ([`MAIN_MENU_IDS`]: the ids GNOME apps give their primary or app menu)
//! for an app that attaches its menu in code. Each is merged into the
//! frame item by item (`split`). Context and popup menus (`selection-menu`,
//! `view-popup-menu`, `tab_menu`...) are never shown: they hold
//! selection-dependent and destructive commands (Safety). Their
//! action names still count as known to the app (design.md L1-4), so L1's
//! commands they name grey out when absent instead of turning into
//! keystroke items (SKL-r2, Papers' Print).

use std::collections::HashSet;
use std::sync::Arc;

use super::split::{drop_seen, split};
use crate::accels::annotate::annotate;
use crate::accels::{AppKeys, Inputs};
use crate::config::accels::Build;
use crate::harvest::model::{AppDraft, BinaryIdentity, Label, MenuDraft, MenuEntry, MenuItemDraft, Target};
use crate::layout::accel::canonical;
use crate::layout::Shortcut;
use crate::menu::{Item, Source};
use crate::model::strip_mnemonic;

/// Ids of the main (primary, hamburger, app) menu, compared after
/// lowercasing and with `-` read as `_`. Spike apps: Text Editor
/// `primary_menu_model`, Loupe, Ptyxis and Calculator `primary_menu`,
/// Files and Papers `app_menu`.
pub(crate) const MAIN_MENU_IDS: &[&str] = &[
    "primary_menu",
    "primary_menu_model",
    "app_menu",
    "main_menu",
    "hamburger_menu",
    "gear_menu",
    "menubar",
    "menu_bar",
];

/// What resolution step 4 takes from a harvest.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Harvested {
    /// The app's own menus as source menus, split by role (`split`): each
    /// tagged with its frame menu; each menu's items with no role in an
    /// untitled menu, which the frame places section by section.
    pub(crate) menus: Vec<Item>,
    /// Non-`app.` action names any of the app's `.ui` menus names, in
    /// first-seen order: actions known to belong to the app (L1-4).
    pub(crate) known: Vec<String>,
    /// The shortcuts dialog, for L1's titles and the actions it names.
    pub(crate) shortcuts: Vec<Shortcut>,
    /// The app's action → accelerator map (`crate::accels`), for its own
    /// items and L1's.
    pub(crate) keys: Arc<AppKeys>,
    /// Items whose sources gave a key that was given up, and why (for
    /// `snake dump`).
    pub(crate) key_notes: Vec<String>,
}

impl Harvested {
    /// From the app's files alone: no accelerator table, and no app id
    /// for the toolkit rule.
    #[cfg(test)]
    pub(crate) fn from_draft(draft: &AppDraft) -> Self {
        Self::with_keys(draft, None, None)
    }

    /// For the app `app_id`, with the accelerator table's entry for its
    /// binary, if any: every item's key from `crate::accels`.
    pub(crate) fn with_keys(draft: &AppDraft, app_id: Option<&str>, table: Option<&Build>) -> Self {
        let keys = AppKeys::new(Inputs::from_draft(draft, app_id, table));
        let mut drafts = draft.menus.clone();
        let mut key_notes: Vec<String> = vec![];
        for menu in &mut drafts {
            for note in annotate(&mut menu.entries, &keys) {
                if !key_notes.contains(&note) {
                    key_notes.push(note);
                }
            }
        }
        let mut known = vec![];
        for menu in &drafts {
            collect_known(&menu.entries, &mut known);
        }
        let mut seen = HashSet::new();
        let mut menus: Vec<Item> = vec![];
        for m in drafts.iter().filter(|m| is_app_menu(m)) {
            let from = provenance(&m.provenance.describe(), &draft.identity);
            // Placed by role first, so each item's place depends on its
            // whole menu; then a command an earlier menu showed is left out.
            // Each menu's untitled leftovers stay a menu of their own, so
            // the frame's trace reports them per app menu.
            for mut menu in split(entries(&m.entries, &from), m.primary, &from) {
                menu.children = crate::frame::tidy(drop_seen(std::mem::take(&mut menu.children), &mut seen));
                if !menu.children.is_empty() {
                    menus.push(menu);
                }
            }
        }
        let shortcuts: Vec<Shortcut> = draft
            .shortcuts
            .iter()
            .map(|s| Shortcut {
                title: s.title.text.clone(),
                accel: s.accelerator.clone().filter(|a| !a.is_empty()),
                action: s.action_name.clone().filter(|a| !a.is_empty()),
            })
            .collect();
        Harvested { menus, known, shortcuts, keys: Arc::new(keys), key_notes }
    }
}

/// Whether a harvested menu is one of the app's own menus: shown from a
/// bar of its window (`harvest::attach`), or, when no `.ui` attaches it,
/// named like a main menu.
pub(crate) fn is_app_menu(menu: &MenuDraft) -> bool {
    menu.shown_in_bar || is_main_menu(&menu.id)
}

pub(crate) fn is_main_menu(id: &str) -> bool {
    let id = id.to_ascii_lowercase().replace('-', "_");
    MAIN_MENU_IDS.contains(&id.as_str())
}

fn collect_known(entries: &[MenuEntry], out: &mut Vec<String>) {
    for entry in entries {
        match entry {
            MenuEntry::Item(item) => {
                let Some(action) = item.action.as_deref() else { continue };
                if !action.starts_with("app.") && crate::actions::action_name_is_valid(action) && action.contains('.') && !out.iter().any(|a| a == action) {
                    out.push(action.to_string());
                }
            }
            MenuEntry::Section(g) | MenuEntry::Submenu(g) => collect_known(&g.entries, out),
        }
    }
}

/// An item's provenance, for `snake dump` and debugging (review FX-5):
/// the `.ui` resource it came from, and the app binary the harvest read
/// (by build id when it has one). Never sent to the extension.
fn provenance(resource: &str, app: &BinaryIdentity) -> String {
    let binary = match &app.build_id {
        Some(id) => format!("build-id {id}"),
        None => format!("{} bytes, mtime {}", app.size, app.mtime_secs),
    };
    format!("harvest {resource} (app {}, {binary})", app.path.display())
}

/// Items of a menu or submenu: sections become separated runs. `from` is
/// their provenance.
fn entries(list: &[MenuEntry], from: &str) -> Vec<Item> {
    let mut out = vec![];
    for entry in list {
        match entry {
            MenuEntry::Item(item) => out.extend(leaf(item, from)),
            MenuEntry::Section(group) => {
                let inner = entries(&group.entries, from);
                if !inner.is_empty() {
                    out.push(Item::separator());
                    out.extend(inner);
                    out.push(Item::separator());
                }
            }
            MenuEntry::Submenu(group) => {
                let children = crate::frame::tidy(entries(&group.entries, from));
                let label = label(group.label.as_ref());
                if !children.is_empty() && !label.is_empty() {
                    out.push(Item::submenu(&label, children).with_provenance(from));
                }
            }
        }
    }
    out
}

fn label(label: Option<&Label>) -> String {
    label.map(|l| strip_mnemonic(&l.text).trim().to_string()).unwrap_or_default()
}

/// An item with an action: an `app.` action runs through org.gtk.Actions
/// only (AT-SPI never lists `app.` actions on a window); a `win.` one is
/// tried exported first, then as an AT-SPI window action; any other scope
/// (`page.`, `doc.`: never exported) through AT-SPI only. AT-SPI lists no
/// parameterized actions, so an item with a target has no AT-SPI source.
/// Then the item's own accelerator. Items with no label or no action
/// (widget slots) are left out.
fn leaf(draft: &MenuItemDraft, from: &str) -> Option<Item> {
    let label = label(draft.label.as_ref());
    let action = draft.action.as_deref().filter(|a| crate::actions::split_detailed(a).is_some())?;
    if label.is_empty() || draft.custom.is_some() {
        return None;
    }
    let target = match &draft.target {
        None => None,
        Some(t) => Some(plain_target(t)?),
    };
    let mut item = Item::item(&label).with_provenance(from);
    if action.starts_with("app.") || action.starts_with("win.") {
        item = item.with_source(Source::GtkAction { name: action.into(), target: target.clone() });
    }
    if target.is_none() && !action.starts_with("app.") {
        item = item.with_source(Source::AtspiAction { name: action.into() });
    }
    // The key `crate::accels` chose, in the form the extension's
    // keystroke synthesizer parses.
    if let Some(accel) = draft.accel.as_deref().and_then(canonical) {
        item = item.with_accel(&accel).with_source(Source::Keys { accel });
    }
    Some(item)
}

/// A target as the plain text `GtkAction` carries: an untyped one as it is,
/// a typed string (`'size'`) unquoted. Other typed targets are left out
/// (None), and so is their item.
fn plain_target(target: &Target) -> Option<String> {
    match target.variant_type.as_deref() {
        None => Some(target.value.clone()),
        Some("s") => {
            let v = target.value.trim();
            let inner = v.strip_prefix('\'').and_then(|v| v.strip_suffix('\''))?;
            (!inner.contains(['\'', '\\'])).then(|| inner.to_string())
        }
        Some(_) => None,
    }
}

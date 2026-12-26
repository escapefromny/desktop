//! An app's action → accelerator map, from honest sources only (plan X1,
//! B1-7; research r7, design R3-7). The same rules apply to every app;
//! nothing here names one.
//!
//! Sources, in precedence order for an item (its action, target, titles,
//! and its own `accel` attribute):
//!
//! 1. a curated menu's `accel` (the curated step uses its menu whole, so
//!    nothing here sees it);
//! 2. the accelerator table for the binary's build-id
//!    ([`AccelFrom::Table`], `crate::config::accels`): the app's runtime
//!    keys, read off its opened UI by a probe;
//! 3. a `GtkShortcut` binding of that action and target in a controller of
//!    the main window's tree ([`AccelFrom::GtkShortcut`],
//!    `harvest::bindings`): the binding itself;
//! 4. a menu `accel` attribute: the item's own, else every `.ui` item of
//!    the same action and target, when they agree
//!    ([`AccelFrom::MenuAttribute`]);
//! 5. the shortcuts dialog: an item naming the action with an accelerator
//!    ([`AccelFrom::ShortcutAction`]), then an accelerator-only item whose
//!    title is one of the item's titles ([`AccelFrom::ShortcutTitle`]);
//! 6. AdwApplication's own `app.shortcuts` = `<Primary>question`
//!    ([`AccelFrom::Toolkit`]), when the app links libadwaita, ships
//!    `<base>/shortcuts-dialog.ui` rooted at `AdwShortcutsDialog`, `<base>`
//!    is its app id as a path (case-insensitive), and no other source has
//!    a key for it.
//!
//! Conflicts give no key rather than a wrong one:
//! - the table wins outright; a binding (3) wins over 4 and 5;
//! - 4 and 5 must agree: when the attribute, the dialog's action item and
//!   its title item give different keys, none is shown; so does a source
//!   that gives one action several keys;
//! - a key claimed for another action (or target) by the table, a
//!   binding, an attribute or a dialog action item shows on neither,
//!   unless the item's own `accel` attribute names it (the app placed it
//!   there itself); the table's own keys are never dropped this way;
//! - a title match is used only when every dialog item of that title
//!   agrees and its key is listed under no other title.
//!
//! A dialog item naming the action without an accelerator gives no key:
//! libadwaita fills in the runtime key when the dialog opens. It only
//! records that the action has one ([`AppKeys::runtime_title`]).
//! Keys are read with `token::key` (first surviving alternative; no
//! unmodified printable keys; never Escape from a binding for one of the
//! frame's commands).

pub(crate) mod annotate;
mod build;
mod decide;
pub(crate) mod token;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(crate) use crate::harvest::model::AccelFrom;

/// An action and, for a parameterized one, its target as plain text.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ActionRef {
    pub(crate) action: String,
    pub(crate) target: Option<String>,
}

impl ActionRef {
    pub(crate) fn new(action: &str, target: Option<&str>) -> Self {
        ActionRef {
            action: action.into(),
            target: target.map(Into::into),
        }
    }

    pub(crate) fn plain(action: &str) -> Self {
        Self::new(action, None)
    }

    pub(crate) fn describe(&self) -> String {
        match &self.target {
            Some(t) => format!("{}({t})", self.action),
            None => self.action.clone(),
        }
    }
}

/// A shortcuts-dialog item as the rules read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct DialogItem {
    pub(crate) title: String,
    pub(crate) accel: Option<String>,
    pub(crate) action: Option<String>,
}

/// Everything the rules read, as written in the app's files and the
/// table (each accelerator text unparsed).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Inputs {
    pub(crate) table: Vec<(ActionRef, String)>,
    /// Bindings of eligible controllers only.
    pub(crate) bindings: Vec<(ActionRef, String)>,
    /// Every menu item's own `accel` attribute.
    pub(crate) attributes: Vec<(ActionRef, String)>,
    pub(crate) dialog: Vec<DialogItem>,
    /// The toolkit rule's conditions hold for the app (source 6).
    pub(crate) toolkit_shortcuts: bool,
}

/// A key for an item, and where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub(crate) accel: String,
    pub(crate) from: AccelFrom,
}

/// The app's sources, indexed. Built once per harvest use; cheap to ask.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AppKeys {
    table: HashMap<ActionRef, String>,
    /// Distinct keys per action, in first-seen order.
    bindings: HashMap<ActionRef, Vec<String>>,
    attributes: HashMap<ActionRef, Vec<String>>,
    by_action: HashMap<String, Vec<String>>,
    /// Actions a dialog item names without an accelerator, with its title.
    runtime: BTreeMap<String, String>,
    /// (action, title) of every dialog item naming an action.
    dialog_titles: Vec<(String, String)>,
    /// Normalized title → each accelerator-only item's key (None when no
    /// alternative survives).
    titles: HashMap<String, Vec<Option<String>>>,
    /// Every key any dialog item lists → the normalized titles listing it.
    listed: HashMap<String, BTreeSet<String>>,
    /// Key → the actions the table, bindings, attributes and dialog
    /// action items give it to.
    claims: HashMap<String, BTreeSet<ActionRef>>,
    toolkit: bool,
    /// What was given up and why, for `snake dump`.
    notes: Vec<String>,
}

/// Strip mnemonics, ellipses (`…` and `...`), case and extra whitespace.
pub(crate) fn normalize_title(s: &str) -> String {
    let s = crate::model::strip_mnemonic(s)
        .replace('…', " ")
        .replace("...", " ");
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

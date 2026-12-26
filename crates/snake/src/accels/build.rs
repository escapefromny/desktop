//! Building [`AppKeys`]: the inputs from a harvest draft and a table
//! entry, then the indexes and the notes on what conflicts.

use std::collections::{BTreeSet, HashMap};

use super::token::{self, is_escape};
use super::{normalize_title, ActionRef, AppKeys, DialogItem, Inputs};
use crate::config::accels::Build;
use crate::frame::keys::action_key;
use crate::harvest::model::{AccelFrom, AppDraft, MenuEntry, Target};
use crate::layout::Shortcut;

impl Inputs {
    /// The sources in a harvest draft (as harvested: each item's `accel`
    /// is its own attribute), the table entry for its binary, and the app
    /// id the toolkit rule compares the shortcuts dialog's place with.
    pub(crate) fn from_draft(
        draft: &AppDraft,
        app_id: Option<&str>,
        table: Option<&Build>,
    ) -> Self {
        let mut attributes = vec![];
        for menu in &draft.menus {
            collect_attributes(&menu.entries, &mut attributes);
        }
        let toolkit = &draft.toolkit;
        let base = app_id.map(|id| format!("/{}", id.replace('.', "/")));
        Inputs {
            table: table
                .into_iter()
                .flat_map(|b| &b.accels)
                .map(|e| {
                    (
                        ActionRef::new(&e.action, e.target.as_deref()),
                        e.accel.clone(),
                    )
                })
                .collect(),
            bindings: draft
                .bindings
                .iter()
                .filter(|b| b.eligible)
                .map(|b| {
                    (
                        ActionRef::new(&b.action, b.target.as_deref()),
                        b.trigger.clone(),
                    )
                })
                .collect(),
            attributes,
            dialog: draft
                .shortcuts
                .iter()
                .map(|s| DialogItem {
                    title: s.title.text.clone(),
                    accel: s.accelerator.clone(),
                    action: s.action_name.clone(),
                })
                .collect(),
            toolkit_shortcuts: toolkit.libadwaita
                && base.is_some_and(|b| {
                    toolkit
                        .shortcuts_dialogs
                        .iter()
                        .any(|d| d.eq_ignore_ascii_case(&b))
                }),
        }
    }
}

fn collect_attributes(entries: &[MenuEntry], out: &mut Vec<(ActionRef, String)>) {
    for entry in entries {
        match entry {
            MenuEntry::Item(it) => {
                let (Some(action), Some(accel)) = (&it.action, &it.accel) else {
                    continue;
                };
                if it.accel_from == Some(AccelFrom::MenuAttribute) {
                    out.push((
                        ActionRef::new(action, it.target.as_ref().map(target_text).as_deref()),
                        accel.clone(),
                    ));
                }
            }
            MenuEntry::Section(g) | MenuEntry::Submenu(g) => collect_attributes(&g.entries, out),
        }
    }
}

/// A menu target as plain text: a typed string unquoted, anything else as
/// written (an item with such a target matches only the same text).
pub(crate) fn target_text(target: &Target) -> String {
    let v = target.value.trim();
    match target.variant_type.as_deref() {
        Some("s") => v
            .strip_prefix('\'')
            .and_then(|v| v.strip_suffix('\''))
            .unwrap_or(v)
            .to_string(),
        _ => target.value.clone(),
    }
}

impl AppKeys {
    /// The shortcuts dialog alone: what L1 reads when it is given no
    /// harvest (its tests, and an app known only by its dialog).
    pub(crate) fn from_shortcuts(shortcuts: &[Shortcut]) -> Self {
        let dialog = shortcuts
            .iter()
            .map(|s| DialogItem {
                title: s.title.clone(),
                accel: s.accel.clone(),
                action: s.action.clone(),
            })
            .collect();
        Self::new(Inputs {
            dialog,
            ..Default::default()
        })
    }

    pub(crate) fn new(inputs: Inputs) -> Self {
        let mut keys = AppKeys {
            toolkit: inputs.toolkit_shortcuts,
            ..Default::default()
        };
        for (at, accel) in &inputs.table {
            if let Some(k) = token::key(accel) {
                keys.table.insert(at.clone(), k);
            }
        }
        for (at, trigger) in &inputs.bindings {
            // A frame command never takes Escape: a dialog's way out.
            let frame_command = action_key(&at.action).is_some();
            if let Some(k) = token::key_where(trigger, |k| !(frame_command && is_escape(k))) {
                add(&mut keys.bindings, at.clone(), k);
            }
        }
        for (at, accel) in &inputs.attributes {
            if let Some(k) = token::key(accel) {
                add(&mut keys.attributes, at.clone(), k);
            }
        }
        for item in &inputs.dialog {
            let title = normalize_title(&item.title);
            if let Some(accel) = &item.accel {
                for k in token::all(accel) {
                    keys.listed.entry(k).or_default().insert(title.clone());
                }
            }
            if let Some(action) = &item.action {
                keys.dialog_titles
                    .push((action.clone(), item.title.clone()));
            }
            match (&item.action, &item.accel) {
                (Some(action), Some(accel)) => {
                    if let Some(k) = token::key(accel) {
                        add(&mut keys.by_action, action.clone(), k);
                    }
                }
                (Some(action), None) => {
                    keys.runtime
                        .entry(action.clone())
                        .or_insert_with(|| item.title.clone());
                }
                (None, Some(accel)) if !title.is_empty() => {
                    keys.titles
                        .entry(title)
                        .or_default()
                        .push(token::key(accel));
                }
                _ => {}
            }
        }
        let mut claims: HashMap<String, BTreeSet<ActionRef>> = HashMap::new();
        let mut claim = |k: &String, at: &ActionRef| {
            claims.entry(k.clone()).or_default().insert(at.clone());
        };
        keys.table.iter().for_each(|(at, k)| claim(k, at));
        for map in [&keys.bindings, &keys.attributes] {
            map.iter()
                .for_each(|(at, ks)| ks.iter().for_each(|k| claim(k, at)));
        }
        for (action, ks) in &keys.by_action {
            ks.iter().for_each(|k| claim(k, &ActionRef::plain(action)));
        }
        keys.claims = claims;
        keys.notes = keys.conflicts();
        keys
    }

    /// Every conflict the indexes hold, in a stable order.
    fn conflicts(&self) -> Vec<String> {
        let mut notes = vec![];
        let several =
            |name: &str, map: &HashMap<ActionRef, Vec<String>>, notes: &mut Vec<String>| {
                for (at, ks) in map.iter().filter(|(_, ks)| ks.len() > 1) {
                    notes.push(format!(
                        "{}: {name} disagree ({}): no key from them",
                        at.describe(),
                        ks.join(", ")
                    ));
                }
            };
        several("GtkShortcut bindings", &self.bindings, &mut notes);
        several("menu accel attributes", &self.attributes, &mut notes);
        for (action, ks) in self.by_action.iter().filter(|(_, ks)| ks.len() > 1) {
            notes.push(format!(
                "{action}: shortcuts dialog items disagree ({}): no key from them",
                ks.join(", ")
            ));
        }
        // One action, several sources: a binding wins; else they must agree.
        let lower = |at: &ActionRef| {
            let mut ks: Vec<&String> = self.attributes.get(at).into_iter().flatten().collect();
            if at.target.is_none() {
                ks.extend(self.by_action.get(&at.action).into_iter().flatten());
            }
            ks
        };
        for (at, bound) in &self.bindings {
            for k in lower(at).into_iter().filter(|k| !bound.contains(k)) {
                notes.push(format!("{}: the GtkShortcut binding wins over {k} from its menu attribute or dialog item", at.describe()));
            }
        }
        for at in self
            .attributes
            .keys()
            .filter(|at| !self.bindings.contains_key(*at))
        {
            let mut ks = lower(at);
            ks.dedup();
            if ks.iter().any(|k| *k != ks[0]) {
                let ks: Vec<&str> = ks.iter().map(|k| k.as_str()).collect();
                notes.push(format!(
                    "{}: its menu attribute and dialog item disagree ({}): no key",
                    at.describe(),
                    ks.join(", ")
                ));
            }
        }
        for (k, ats) in self.claims.iter().filter(|(_, a)| a.len() > 1) {
            let names: Vec<String> = ats.iter().map(ActionRef::describe).collect();
            notes.push(format!("{k}: claimed by {}: shown on none, except on an item whose own accel attribute names it", names.join(", ")));
        }
        for (title, ks) in &self.titles {
            if ks.iter().any(|k| k != &ks[0]) {
                notes.push(format!(
                    "dialog title {title:?}: its items disagree: no key by this title"
                ));
            }
        }
        for (k, titles) in self.listed.iter().filter(|(_, t)| t.len() > 1) {
            let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
            notes.push(format!(
                "{k}: listed under several dialog titles ({}): no key by these titles",
                titles.join(", ")
            ));
        }
        notes.sort();
        notes
    }
}

fn add<K: std::hash::Hash + Eq>(map: &mut HashMap<K, Vec<String>>, at: K, key: String) {
    let ks = map.entry(at).or_default();
    if !ks.contains(&key) {
        ks.push(key);
    }
}

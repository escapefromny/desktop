//! Asking [`AppKeys`] for an item's key (the rules are in `mod.rs`).

use super::{normalize_title, token, AccelFrom, ActionRef, AppKeys, Key};

/// The toolkit's key for `app.shortcuts` (source 6).
pub(crate) const TOOLKIT_SHORTCUTS: (&str, &str) = ("app.shortcuts", "<Primary>question");

/// What one source says about an action: one key, or keys that disagree.
fn one(keys: &[String]) -> Option<String> {
    keys.split_first()
        .filter(|(first, rest)| rest.iter().all(|k| k == *first))
        .map(|(f, _)| f.clone())
}

impl AppKeys {
    /// The key of an item run by `at`, whose titles (its label, and the
    /// names of the command it is) are `titles`, and whose own `accel`
    /// attribute is `own`. None when no source gives one or they conflict.
    pub(crate) fn key(&self, at: &ActionRef, titles: &[&str], own: Option<&str>) -> Option<Key> {
        if let Some(accel) = self.table.get(at) {
            return Some(Key {
                accel: accel.clone(),
                from: AccelFrom::Table,
            });
        }
        let own = own.and_then(token::key);
        let (accel, from) = match self.bindings.get(at) {
            Some(ks) => (one(ks)?, AccelFrom::GtkShortcut),
            None => self.lower(at, titles, own.as_deref())?,
        };
        let elsewhere = self
            .claims
            .get(&accel)
            .is_some_and(|ats| ats.iter().any(|a| a != at));
        if elsewhere && own.as_deref() != Some(accel.as_str()) {
            return None;
        }
        Some(Key { accel, from })
    }

    /// Why `key` gives no key although a source has one for the item:
    /// for `snake dump`. None when it gives one, or no source speaks.
    pub(crate) fn why_none(
        &self,
        at: &ActionRef,
        titles: &[&str],
        own: Option<&str>,
    ) -> Option<String> {
        if self.key(at, titles, own).is_some() {
            return None;
        }
        let own = own.and_then(token::key);
        let said: Vec<(Option<String>, AccelFrom)> = match self.bindings.get(at) {
            Some(ks) => vec![(one(ks), AccelFrom::GtkShortcut)],
            None => self.said(at, titles, own.as_deref()),
        };
        let what = |(k, from): &(Option<String>, AccelFrom)| {
            format!("{from:?} {}", k.as_deref().unwrap_or("(several)"))
        };
        let what: Vec<String> = said.iter().map(what).collect();
        match said.as_slice() {
            [] => None,
            [(Some(k), _)] => Some(format!("{}: {} is another action's too", at.describe(), k)),
            _ if said.iter().all(|(k, _)| k.is_some() && *k == said[0].0) => Some(format!(
                "{}: {} is another action's too",
                at.describe(),
                said[0].0.as_deref().unwrap_or("")
            )),
            _ => Some(format!(
                "{}: sources disagree ({})",
                at.describe(),
                what.join(", ")
            )),
        }
    }

    /// What sources 4 and 5 say about the item.
    fn said(
        &self,
        at: &ActionRef,
        titles: &[&str],
        own: Option<&str>,
    ) -> Vec<(Option<String>, AccelFrom)> {
        let mut said: Vec<(Option<String>, AccelFrom)> = vec![];
        match own {
            Some(own) => said.push((Some(own.to_string()), AccelFrom::MenuAttribute)),
            None => said.extend(
                self.attributes
                    .get(at)
                    .map(|ks| (one(ks), AccelFrom::MenuAttribute)),
            ),
        }
        if at.target.is_none() {
            said.extend(
                self.by_action
                    .get(&at.action)
                    .map(|ks| (one(ks), AccelFrom::ShortcutAction)),
            );
        }
        said.extend(
            self.titled(titles)
                .map(|k| (Some(k), AccelFrom::ShortcutTitle)),
        );
        said
    }

    /// Sources 4 to 6: the attributes and the dialog must agree.
    fn lower(
        &self,
        at: &ActionRef,
        titles: &[&str],
        own: Option<&str>,
    ) -> Option<(String, AccelFrom)> {
        let said = self.said(at, titles, own);
        let Some((first, from)) = said.first() else {
            let (action, accel) = TOOLKIT_SHORTCUTS;
            let toolkit = self.toolkit && at.action == action && at.target.is_none();
            return toolkit.then(|| (accel.to_string(), AccelFrom::Toolkit));
        };
        let first = first.clone()?;
        said.iter()
            .all(|(k, _)| k.as_ref() == Some(&first))
            .then_some((first, *from))
    }

    /// The key an accelerator-only dialog item gives the first of `titles`
    /// it can: every item of that title agrees, and no other title lists
    /// the key.
    pub(crate) fn titled(&self, titles: &[&str]) -> Option<String> {
        titles.iter().find_map(|t| {
            let t = normalize_title(t);
            let keys = self.titles.get(&t)?;
            let key = keys.first()?.clone()?;
            let agree = keys.iter().all(|k| k.as_ref() == Some(&key));
            let alone = self
                .listed
                .get(&key)
                .is_none_or(|ts| ts.iter().all(|other| *other == t));
            (agree && alone).then_some(key)
        })
    }

    /// The dialog title of an item naming `action` without an
    /// accelerator: the app has a key for it, set at runtime, which no
    /// file says.
    pub(crate) fn runtime_title(&self, action: &str) -> Option<&str> {
        self.runtime.get(action).map(String::as_str)
    }

    /// Every action with a runtime key only, and its dialog title.
    pub(crate) fn runtime_actions(&self) -> Vec<(&str, &str)> {
        self.runtime
            .iter()
            .map(|(a, t)| (a.as_str(), t.as_str()))
            .collect()
    }

    /// The titles dialog items give `action` (with or without a key).
    pub(crate) fn dialog_titles(&self, action: &str) -> Vec<&str> {
        self.dialog_titles
            .iter()
            .filter(|(a, _)| a == action)
            .map(|(_, t)| t.as_str())
            .collect()
    }

    /// What was given up and why.
    pub(crate) fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Every action the table gives a key, with it.
    pub(crate) fn table_keys(&self) -> Vec<(&ActionRef, &str)> {
        let mut out: Vec<(&ActionRef, &str)> =
            self.table.iter().map(|(a, k)| (a, k.as_str())).collect();
        out.sort();
        out
    }
}

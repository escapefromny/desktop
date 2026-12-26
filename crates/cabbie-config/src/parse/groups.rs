//! `groups.toml`: named app groups and title groups.
//!
//! ```toml
//! [app]
//! terminals = ["gnome-terminal", ".*ghostty.*"]
//! browsers = ["@browsers_firefox", "@browsers_chrome", "discord"]
//! dialogs_escape = [{ app = ".*nautilus", title = "preferences|.*properties" }]
//!
//! [title]
//! thunderbird_compose_titles = ["Write:.*", "Compose:.*"]
//! ```
//!
//! An app group's items are app patterns, `@app_group`s and app rule
//! tables; a title group's items are title patterns and `@title_group`s.
//! A value may be a single item or a list. Groups may refer to each other in
//! any order, but not in a cycle, and a name is defined once across both
//! sections. Every group is compiled once.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::pattern::{group_place, matcher};
use super::scope::{GroupLookup, GroupTable, Lookup, is_identifier};
use super::value::{Val, check_top_keys, table};
use crate::error::Diag;
use crate::pattern::{Group, GroupKind};

/// Parses `groups.toml`. On a syntax error the table is poisoned, so other
/// files' references to groups are not reported as unknown.
pub(crate) fn parse(d: &mut Diag<'_>) -> GroupTable {
    let text = d.text;
    let Some(doc) = super::config_document(d, text) else {
        return GroupTable {
            poisoned: true,
            ..GroupTable::default()
        };
    };
    let doc = doc.get_ref();
    check_top_keys(
        d,
        doc,
        GroupKind::NAMES,
        "groups.toml (groups go under [app] or [title])",
    );
    let mut raw = BTreeMap::new();
    let mut table_out = GroupTable::default();
    for &kind in GroupKind::ALL {
        let Some(section) = doc.get(kind.name()).and_then(|v| table(d, v)) else {
            continue;
        };
        for (key, value) in section.iter() {
            let name = key.get_ref().as_ref();
            if !is_identifier(name) {
                d.error(
                    key.span().start,
                    format!("invalid group name `{name}`; use letters, digits and `_`"),
                );
                table_out.broken.insert(name.to_owned());
            } else if raw.contains_key(name) {
                d.error(
                    key.span().start,
                    format!("group `{name}` is defined under both [app] and [title]"),
                );
            } else {
                raw.insert(name, (kind, value));
            }
        }
    }
    let mut resolver = Resolver {
        raw: &raw,
        done: BTreeMap::new(),
        stack: Vec::new(),
    };
    for &name in raw.keys() {
        resolver.resolve(d, name);
    }
    for (name, group) in resolver.done {
        match group {
            Some(g) => table_out.groups.insert(g),
            None => {
                table_out.broken.insert(name.to_owned());
            }
        }
    }
    table_out
}

struct Resolver<'a, 'i> {
    raw: &'a BTreeMap<&'a str, (GroupKind, &'a Val<'i>)>,
    done: BTreeMap<&'a str, Option<Arc<Group>>>,
    stack: Vec<&'a str>,
}

impl<'a> Resolver<'a, '_> {
    fn resolve(&mut self, d: &mut Diag<'_>, name: &'a str) -> Option<Arc<Group>> {
        if let Some(done) = self.done.get(name) {
            return done.clone();
        }
        let (kind, value) = self.raw[name];
        self.stack.push(name);
        let group = matcher(d, value, self, group_place(kind), name)
            .map(|m| Arc::new(Group::new(name.to_owned(), kind, m)));
        self.stack.pop();
        self.done.insert(name, group.clone());
        group
    }
}

impl GroupLookup for Resolver<'_, '_> {
    fn lookup(&mut self, d: &mut Diag<'_>, name: &str, offset: usize) -> Lookup<Arc<Group>> {
        let Some((&name, _)) = self.raw.get_key_value(name) else {
            return Lookup::Missing;
        };
        if let Some(start) = self.stack.iter().position(|&n| n == name) {
            let mut path: Vec<String> = self.stack[start..]
                .iter()
                .map(|n| format!("`@{n}`"))
                .collect();
            path.push(format!("`@{name}`"));
            d.error(
                offset,
                format!(
                    "groups refer to each other in a cycle: {}",
                    path.join(" → ")
                ),
            );
            return Lookup::Broken;
        }
        match self.resolve(d, name) {
            Some(g) => Lookup::Found(g),
            None => Lookup::Broken,
        }
    }
}

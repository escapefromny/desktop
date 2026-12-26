//! Keymap files (`[[keymap]]`), and the table plumbing modmap files share
//! with them.
//!
//! ```toml
//! [[keymap]]
//! name = "Firefox"
//! when = { app = "@browsers_firefox" }
//! [keymap.map]
//! "Cmd-Comma" = ["Ctrl-T", { text = "about:preferences" }, "Enter"]
//! ```

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use toml::de::DeValue;

use super::action::{Slot, action};
use super::scope::Scope;
use super::value::{
    Table, Val, check_keys, check_top_keys, chord_at, in_file_order, string, table,
};
use super::when::condition;
use crate::chord::InputCombo;
use crate::condition::Condition;
use crate::error::{Diag, Location};
use crate::keymap::{Keymap, Origin};

/// The tables of the arrays named in `kinds`, in file order, with the kind
/// each came from.
pub(super) fn tables<'a, 'i>(
    d: &mut Diag<'_>,
    doc: &'a Table<'i>,
    kinds: &[&'static str],
) -> Vec<(&'static str, &'a Val<'i>, &'a Table<'i>)> {
    let mut out = Vec::new();
    for &kind in kinds {
        let Some(v) = doc.get(kind) else { continue };
        let DeValue::Array(items) = v.get_ref() else {
            d.error(
                v.span().start,
                format!("`{kind}` must be [[{kind}]] tables"),
            );
            continue;
        };
        for item in items.iter() {
            if let Some(t) = table(d, item) {
                out.push((kind, item, t));
            }
        }
    }
    out.sort_by_key(|(_, v, _)| v.span().start);
    out
}

/// The `name` and `when` every keymap and modmap has.
pub(super) fn header(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    t: &Table<'_>,
    kind: &str,
    scope: &mut Scope<'_>,
) -> Option<(String, Condition)> {
    let name = match t.get("name") {
        None => {
            d.error(v.span().start, format!("a {kind} needs a `name`"));
            None
        }
        Some(n) => string(d, n).and_then(|s| {
            if s.trim().is_empty() {
                d.error(n.span().start, format!("a {kind} name cannot be empty"));
                None
            } else {
                Some(s.to_owned())
            }
        }),
    };
    let when = match t.get("when") {
        None => Some(Condition::default()),
        Some(w) => condition(d, w, scope),
    };
    Some((name?, when?))
}

pub(super) fn origin(d: &Diag<'_>, path: &Arc<Path>, v: &Val<'_>) -> Origin {
    Origin {
        path: path.clone(),
        location: Location::of(d.text, v.span().start),
    }
}

/// Parses a `keymaps/*.toml` file.
pub(crate) fn keymaps(d: &mut Diag<'_>, path: &Arc<Path>, scope: &mut Scope<'_>) -> Vec<Keymap> {
    let text = d.text;
    let Some(doc) = super::config_document(d, text) else {
        return Vec::new();
    };
    let doc = doc.get_ref();
    check_top_keys(
        d,
        doc,
        &["keymap"],
        "a keymap file (it holds [[keymap]] tables)",
    );
    let mut out = Vec::new();
    for (_, v, t) in tables(d, doc, &["keymap"]) {
        check_keys(d, t, &["name", "when", "map"], "a keymap");
        let header = header(d, v, t, "keymap", scope);
        let mut map = BTreeMap::new();
        let mut ok = true;
        if let Some(m) = t.get("map").and_then(|m| table(d, m)) {
            let mut seen: BTreeMap<InputCombo, (usize, &str)> = BTreeMap::new();
            for (key, value) in in_file_order(m) {
                let written = key.get_ref().as_ref();
                let combo = chord_at::<InputCombo>(d, key.span(), written);
                let act = action(d, value, scope, Slot::Entry);
                let (Some(combo), Some(act)) = (combo, act) else {
                    ok = false;
                    continue;
                };
                if let Some(&(first_at, first)) = seen.get(&combo) {
                    let line = Location::of(d.text, first_at).line;
                    d.error(
                        key.span().start,
                        format!("`{written}` is the same combo as `{first}` on line {line}"),
                    );
                    ok = false;
                    continue;
                }
                seen.insert(combo, (key.span().start, written));
                map.insert(combo, act);
            }
        }
        if let (Some((name, when)), true) = (header, ok) {
            out.push(Keymap {
                name,
                origin: origin(d, path, v),
                when,
                map,
            });
        }
    }
    out
}

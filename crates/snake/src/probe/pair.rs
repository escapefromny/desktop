//! Pairing what the opened dialog shows with the dialog's `.ui`.
//!
//! The dialog shows the `.ui`'s sections and items in order (right-to-left
//! items hidden in a left-to-right locale, and already left out of the
//! `.ui` side). Each shown section must have the `.ui` section's title and
//! as many items, and each shown title must be the `.ui` msgid exactly;
//! any difference fails the whole pairing, since a shifted pairing would
//! put keys on the wrong actions. Only items naming an action give keys:
//! their key is what the app set at runtime, which no file states.

use super::labels;
use super::read::ShownSection;
use crate::actions::action_name_is_valid;
use crate::config::curated::gvariant::is_gvariant_text;
use crate::harvest::shortcuts::DialogSection;

/// One runtime key read off the dialog.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Key {
    pub(crate) action: String,
    pub(crate) target: Option<String>,
    pub(crate) accel: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Paired {
    /// Sorted by action, then target.
    pub(crate) keys: Vec<Key>,
    /// One line per item naming an action: what was read, or why not.
    pub(crate) lines: Vec<String>,
}

/// The keys of the dialog's action items, or why the dialog and its `.ui`
/// do not pair.
pub(crate) fn pair(ui: &[DialogSection], shown: &[ShownSection]) -> Result<Paired, String> {
    if ui.len() != shown.len() {
        return Err(format!(
            "the dialog shows {} sections, its .ui has {}",
            shown.len(),
            ui.len()
        ));
    }
    let mut found: Vec<Key> = Vec::new();
    let mut lines = Vec::new();
    for (j, (u, s)) in ui.iter().zip(shown).enumerate() {
        let want = u.title.as_deref().unwrap_or("");
        let at = format!("section {} ({want:?})", j + 1);
        if s.title != want {
            return Err(format!("{at}: the dialog titles it {:?}", s.title));
        }
        if u.items.len() != s.items.len() {
            return Err(format!(
                "{at}: the dialog shows {} items, the .ui has {}",
                s.items.len(),
                u.items.len()
            ));
        }
        for (i, (ui_item, shown_item)) in u.items.iter().zip(&s.items).enumerate() {
            if ui_item.title != shown_item.title {
                return Err(format!(
                    "{at} item {}: the dialog shows {:?}, the .ui says {:?}",
                    i + 1,
                    shown_item.title,
                    ui_item.title
                ));
            }
            let Some(name) = &ui_item.action_name else {
                continue;
            };
            let head = format!("{name} {:?} shows {:?}", ui_item.title, shown_item.label);
            let action = match action_of(name, ui_item.action_target.as_deref()) {
                Ok(a) => a,
                Err(e) => {
                    lines.push(format!("{head}: not recorded ({e})"));
                    continue;
                }
            };
            match labels::first(&shown_item.label, shown_item.alternatives) {
                Ok(Some(accel)) => {
                    lines.push(format!("{head}: {accel}"));
                    found.push(Key {
                        action: action.0,
                        target: action.1,
                        accel,
                    });
                }
                Ok(None) => lines.push(format!("{head}: no key at runtime")),
                Err(e) => lines.push(format!("{head}: not recorded ({e})")),
            }
        }
    }
    Ok(Paired {
        keys: one_per_action(found, &mut lines),
        lines,
    })
}

/// Two items for one action and target show the same runtime keys; keep
/// one. If they ever differ, keep neither.
fn one_per_action(found: Vec<Key>, lines: &mut Vec<String>) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::new();
    let mut dropped: Vec<(String, Option<String>)> = Vec::new();
    for k in &found {
        let same = |o: &Key| o.action == k.action && o.target == k.target;
        if dropped
            .iter()
            .any(|(a, t)| *a == k.action && *t == k.target)
        {
            continue;
        }
        match keys.iter().position(same) {
            Some(i) if keys[i].accel != k.accel => {
                lines.push(format!(
                    "{}: items disagree ({} and {}): not recorded",
                    k.action, keys[i].accel, k.accel
                ));
                keys.remove(i);
                dropped.push((k.action.clone(), k.target.clone()));
            }
            Some(_) => {}
            None => keys.push(k.clone()),
        }
    }
    keys.sort();
    keys
}

/// The action and plain target an item names: `scope.name`, a detailed
/// `scope.name::target`, or `action-target` holding a quoted string or a
/// plain word.
fn action_of(name: &str, target: Option<&str>) -> Result<(String, Option<String>), String> {
    let (name, detailed) = match name.split_once("::") {
        Some((n, t)) => (n, Some(t.to_string())),
        None => (name, None),
    };
    if !(action_name_is_valid(name) && name.contains('.')) {
        return Err(format!("{name:?} is not an action name"));
    }
    let target = match (detailed, target) {
        (Some(_), Some(_)) => return Err("a detailed name and an action-target".into()),
        (Some(t), None) => Some(t),
        (None, Some(t)) => Some(plain(t)?),
        (None, None) => None,
    };
    Ok((name.to_string(), target))
}

/// GVariant text as a table's plain target.
fn plain(text: &str) -> Result<String, String> {
    let t = text.trim();
    for q in ['\'', '"'] {
        if let Some(inner) = t.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            if !inner.is_empty() && !inner.contains(['\'', '"', '\\']) {
                return Ok(inner.to_string());
            }
        }
    }
    if !t.is_empty() && !t.contains(char::is_whitespace) && !is_gvariant_text(t) {
        return Ok(t.to_string());
    }
    Err(format!("target {text:?} is not a plain value"))
}

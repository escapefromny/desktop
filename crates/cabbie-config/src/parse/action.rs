//! Parses keymap actions (keys.md, Actions).
//!
//! Where a form may appear:
//! - `sleep_ms` only inside a sequence;
//! - `multitap` only as a whole entry;
//! - `"ignore"` and `"pass"` anywhere except inside a sequence, including
//!   a latch branch the sequence runs;
//! - `bind` anywhere, but inside a sequence only `set` actions may follow
//!   it (docs/config-extensions.md, A bind at the end of a sequence);
//! - everything else anywhere, and sequences nest.

use std::time::Duration;

use toml::de::DeValue;

use super::action_state::{latch, set, state_ref, text};
use super::scope::Scope;
use super::value::{Table, Val, argv, array, check_keys, chord_at, int_in, mismatch, string};
use crate::action::{Action, Builtin};
use crate::chord::OutputChord;
use crate::error::Diag;

/// Where an action appears.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    /// The whole right-hand side of a keymap entry.
    Entry,
    /// An element of a sequence.
    Sequence,
    /// A latch's `on` or `off`, or a multitap element.
    Branch,
    /// A latch's `on` or `off` inside a sequence: the sequence goes on
    /// after it.
    SequenceBranch,
}

impl Slot {
    /// The slot of a latch branch in this slot.
    pub(crate) fn branch(self) -> Slot {
        match self {
            Slot::Sequence | Slot::SequenceBranch => Slot::SequenceBranch,
            Slot::Entry | Slot::Branch => Slot::Branch,
        }
    }
}

const FORMS: &[&str] = &[
    "bind", "sleep_ms", "text", "unicode", "set", "latch", "multitap", "exec", "builtin", "notify",
];

const AFTER_BIND: &str = "only `set` can follow a `bind` in a sequence: the bind keeps its \
     modifiers down until the role is released, so it goes last";

/// Whether running `a` can start a bind: it is one, or a sequence or latch
/// branch holds one.
fn may_bind(a: &Action) -> bool {
    match a {
        Action::Bind(_) => true,
        Action::Sequence(items) => items.iter().any(may_bind),
        Action::Latch { on, off, .. } => may_bind(on) || may_bind(off),
        _ => false,
    }
}

/// Parses an action, or reports every problem in it.
pub(crate) fn action(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    scope: &Scope<'_>,
    slot: Slot,
) -> Option<Action> {
    let at = v.span().start;
    match v.get_ref() {
        DeValue::String(s) => word(d, v, s, slot),
        DeValue::Array(items) => {
            if items.is_empty() {
                d.error(
                    at,
                    "an empty sequence does nothing; write \"ignore\" to swallow a combo",
                );
                return None;
            }
            let mut out = Vec::new();
            let mut ok = true;
            // Whether an earlier element can start a bind.
            let mut bound = false;
            for item in items.iter() {
                match action(d, item, scope, Slot::Sequence) {
                    Some(a) if bound && !matches!(a, Action::Set { .. }) => {
                        d.error(item.span().start, AFTER_BIND);
                        ok = false;
                    }
                    Some(a) => {
                        bound |= may_bind(&a);
                        out.push(a);
                    }
                    None => ok = false,
                }
            }
            ok.then_some(Action::Sequence(out))
        }
        DeValue::Table(t) => table_form(d, v, t, scope, slot),
        _ => {
            mismatch(
                d,
                v,
                "an action (a chord or keyword string, a sequence or an action table)",
            );
            None
        }
    }
}

fn word(d: &mut Diag<'_>, v: &Val<'_>, s: &str, slot: Slot) -> Option<Action> {
    let at = v.span().start;
    let action = match s {
        "ignore" => Action::Ignore,
        "pass" => Action::Pass,
        "launcher" => return Some(Action::Launcher),
        _ if state_ref(s).is_some() => {
            d.error(at, format!("`{s}` reads a state variable, which only works as the value of text, unicode or set"));
            return None;
        }
        _ => return chord_at::<OutputChord>(d, v.span(), s).map(Action::Chord),
    };
    if matches!(slot, Slot::Sequence | Slot::SequenceBranch) {
        d.error(at, format!("\"{s}\" cannot be part of a sequence"));
        return None;
    }
    Some(action)
}

fn table_form(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    t: &Table<'_>,
    scope: &Scope<'_>,
    slot: Slot,
) -> Option<Action> {
    let at = v.span().start;
    let forms: Vec<&str> = FORMS
        .iter()
        .copied()
        .filter(|f| t.contains_key(*f))
        .collect();
    let form = match forms[..] {
        [form] => form,
        [] => {
            check_keys(d, t, FORMS, "an action table");
            d.error(
                at,
                format!("an action table needs one of: {}", FORMS.join(", ")),
            );
            return None;
        }
        _ => {
            d.error(
                at,
                format!(
                    "an action table has one action, not {}",
                    forms.join(" and ")
                ),
            );
            return None;
        }
    };
    let allowed: &[&str] = match form {
        "set" => &["set", "value"],
        "latch" => &["latch", "on", "off", "then"],
        _ => std::slice::from_ref(&form),
    };
    check_keys(d, t, allowed, &format!("a `{form}` action"));
    let value = &t[form];
    let misplaced = match (form, slot) {
        ("sleep_ms", Slot::Entry | Slot::Branch | Slot::SequenceBranch) => {
            Some("`sleep_ms` only works inside a sequence")
        }
        ("multitap", Slot::Sequence | Slot::Branch | Slot::SequenceBranch) => {
            Some("`multitap` only works as a whole keymap entry")
        }
        _ => None,
    };
    if let Some(reason) = misplaced {
        d.error(at, reason);
        return None;
    }
    match form {
        "bind" => bind(d, value),
        "sleep_ms" => int_in(d, value, 0, 2000, "`sleep_ms`")
            .map(|ms| Action::Sleep(Duration::from_millis(ms as u64))),
        "text" => text(d, value, scope, false).map(Action::Text),
        "unicode" => text(d, value, scope, true).map(Action::Unicode),
        "set" => set(d, v, t, scope),
        "latch" => latch(d, v, t, scope, slot.branch()),
        "multitap" => multitap(d, value, scope),
        "exec" => argv(d, value).map(Action::Exec),
        "notify" => notify(d, value),
        _ => builtin(d, value),
    }
}

/// `{ notify = "…" }`: some text, which may span lines.
fn notify(d: &mut Diag<'_>, v: &Val<'_>) -> Option<Action> {
    let s = string(d, v)?;
    if s.trim().is_empty() {
        d.error(v.span().start, "`notify` needs something to show");
        return None;
    }
    if let Some((i, c)) = s.char_indices().find(|&(_, c)| c.is_control() && c != '\n') {
        let at = super::value::inner_offset(d.text, v.span(), s, i);
        d.error(
            at,
            format!("`notify` cannot show the control character {c:?}"),
        );
        return None;
    }
    Some(Action::Notify(s.to_owned()))
}

fn bind(d: &mut Diag<'_>, v: &Val<'_>) -> Option<Action> {
    let s = string(d, v)?;
    let chord: OutputChord = chord_at(d, v.span(), s)?;
    if chord.mods.is_empty() {
        d.error(
            v.span().start,
            format!("`bind` holds output modifiers, and `{s}` has none"),
        );
        return None;
    }
    Some(Action::Bind(chord))
}

fn multitap(d: &mut Diag<'_>, v: &Val<'_>, scope: &Scope<'_>) -> Option<Action> {
    let items = array(d, v)?;
    if items.len() < 2 {
        d.error(
            v.span().start,
            "`multitap` needs an action for at least one and two taps",
        );
        return None;
    }
    let mut out = Vec::new();
    let mut ok = true;
    for item in items {
        match action(d, item, scope, Slot::Branch) {
            Some(a) => out.push(a),
            None => ok = false,
        }
    }
    ok.then_some(Action::Multitap(out))
}

fn builtin(d: &mut Diag<'_>, v: &Val<'_>) -> Option<Action> {
    let name = string(d, v)?;
    let b = Builtin::from_name(name);
    if b.is_none() {
        d.error(
            v.span().start,
            format!(
                "unknown builtin `{name}`; expected one of: {}",
                Builtin::names_list()
            ),
        );
    }
    b.map(Action::Builtin)
}

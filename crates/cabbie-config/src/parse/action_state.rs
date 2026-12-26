//! The action forms that read or write state variables: `text`,
//! `unicode`, `set` and `latch`, and the `$name` syntax they share.

use toml::de::DeValue;

use super::action::{Slot, action};
use super::scope::{Lookup, Scope, is_identifier};
use super::value::{Table, Val, inner_offset, mismatch, string};
use super::when::unknown_state;
use crate::action::{Action, LatchThen, SetValue, TextValue};
use crate::error::Diag;
use crate::state::{StateId, StateKind, StateValue};
use crate::text::us_keystroke;

/// `$name` → `Some(name)`. `$$…` is a literal starting with `$`, and a `$`
/// not followed by an identifier is literal text.
pub(super) fn state_ref(s: &str) -> Option<&str> {
    s.strip_prefix('$').filter(|rest| is_identifier(rest))
}

/// The literal a string stands for: `$$x` is `$x`.
fn literal(s: &str) -> &str {
    if s.starts_with("$$") { &s[1..] } else { s }
}

/// A state reference of `kind` at `v`, or an error.
fn state_of(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    scope: &Scope<'_>,
    name: &str,
    kind: StateKind,
    role: &str,
) -> Option<StateId> {
    match scope.states.lookup(name) {
        Lookup::Found((id, found)) if found == kind => Some(id),
        Lookup::Found((_, found)) => {
            d.error(
                v.span().start,
                format!(
                    "{role} needs {}, and `{name}` is {}",
                    kind.describe(),
                    found.describe()
                ),
            );
            None
        }
        Lookup::Missing => {
            d.error(v.span().start, unknown_state(name));
            None
        }
        Lookup::Broken => None,
    }
}

pub(super) fn text(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    scope: &Scope<'_>,
    unicode: bool,
) -> Option<TextValue> {
    let form = if unicode { "`unicode`" } else { "`text`" };
    let s = string(d, v)?;
    if let Some(name) = state_ref(s) {
        return state_of(d, v, scope, name, StateKind::Str, form).map(TextValue::State);
    }
    let lit = literal(s);
    if lit.is_empty() {
        d.error(v.span().start, format!("{form} needs something to type"));
        return None;
    }
    let bad = if unicode {
        lit.char_indices().find(|(_, c)| c.is_control())
    } else {
        lit.char_indices().find(|&(_, c)| us_keystroke(c).is_none())
    };
    if let Some((i, c)) = bad {
        let i = i + (s.len() - lit.len());
        let at = inner_offset(d.text, v.span(), s, i);
        let reason = if unicode {
            format!("`unicode` cannot type the control character {c:?}")
        } else {
            format!("`text` types US-layout keys, and {c:?} has none; use `unicode`")
        };
        d.error(at, reason);
        return None;
    }
    Some(TextValue::Literal(lit.to_owned()))
}

pub(super) fn set(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    t: &Table<'_>,
    scope: &Scope<'_>,
) -> Option<Action> {
    let target = &t["set"];
    let name = string(d, target)?;
    let (var, kind) = match scope.states.lookup(name) {
        Lookup::Found(found) => found,
        Lookup::Missing => {
            d.error(target.span().start, unknown_state(name));
            return None;
        }
        Lookup::Broken => return None,
    };
    let Some(value) = t.get("value") else {
        d.error(
            v.span().start,
            format!("`set` needs a `value` for `{name}`"),
        );
        return None;
    };
    let role = format!("`set = \"{name}\"`");
    let value = match (kind, value.get_ref()) {
        (_, DeValue::String(s)) if state_ref(s).is_some() => {
            let source = state_ref(s).expect("checked");
            SetValue::State(state_of(d, value, scope, source, kind, &role)?)
        }
        (StateKind::Bool, DeValue::Boolean(b)) => SetValue::Literal(StateValue::Bool(*b)),
        (StateKind::Str, DeValue::String(s)) => {
            SetValue::Literal(StateValue::Str(literal(s).into()))
        }
        _ => {
            mismatch(d, value, &format!("{} for `{name}`", kind.describe()));
            return None;
        }
    };
    Some(Action::Set { var, value })
}

pub(super) fn latch(
    d: &mut Diag<'_>,
    v: &Val<'_>,
    t: &Table<'_>,
    scope: &Scope<'_>,
    branch_slot: Slot,
) -> Option<Action> {
    let target = &t["latch"];
    let var = string(d, target)
        .and_then(|name| state_of(d, target, scope, name, StateKind::Bool, "`latch`"));
    let mut branch = |key: &str| match t.get(key) {
        Some(b) => action(d, b, scope, branch_slot),
        None => {
            d.error(v.span().start, format!("`latch` needs `{key}`"));
            None
        }
    };
    let on = branch("on");
    let off = branch("off");
    let then = match t.get("then") {
        None => {
            d.error(
                v.span().start,
                "`latch` needs `then` (\"toggle\" or \"keep\")",
            );
            None
        }
        Some(tv) => string(d, tv).and_then(|s| {
            let then = LatchThen::from_name(s);
            if then.is_none() {
                d.error(
                    tv.span().start,
                    format!("unknown `then` `{s}`; expected toggle, keep"),
                );
            }
            then
        }),
    };
    Some(Action::Latch {
        var: var?,
        on: Box::new(on?),
        off: Box::new(off?),
        then: then?,
    })
}

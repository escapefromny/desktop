//! Writing an action back in config syntax, for `cabbie test` and
//! diagnostics.

use std::fmt;

use super::{Action, SetValue, TextValue};
use crate::state::{StateId, StateValue, States};

/// An action in canonical config syntax, as a TOML inline value: chords in
/// canonical form (`"Ctrl-Shift-T"`), tables with their keys in the order
/// the config documents them, strings quoted with TOML escapes. State
/// variables are written by name, so the text needs the config's
/// [`States`].
#[derive(Debug, Clone, Copy)]
pub struct Show<'a> {
    action: &'a Action,
    states: &'a States,
}

impl Action {
    /// This action in canonical config syntax.
    pub fn show<'a>(&'a self, states: &'a States) -> Show<'a> {
        Show {
            action: self,
            states,
        }
    }
}

/// Writes `s` as a TOML basic string.
fn quoted(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result {
    f.write_str("\"")?;
    for c in s.chars() {
        match c {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\t' => f.write_str("\\t")?,
            '\r' => f.write_str("\\r")?,
            c if c.is_control() => write!(f, "\\u{:04X}", c as u32)?,
            c => write!(f, "{c}")?,
        }
    }
    f.write_str("\"")
}

impl Show<'_> {
    fn name(&self, id: StateId) -> &str {
        self.states.get(id).name()
    }

    /// A text value: a literal starting with `$` is written as `$$…`.
    fn text(&self, f: &mut fmt::Formatter<'_>, v: &TextValue) -> fmt::Result {
        match v {
            TextValue::Literal(s) if s.starts_with('$') => quoted(f, &format!("${s}")),
            TextValue::Literal(s) => quoted(f, s),
            TextValue::State(id) => quoted(f, &format!("${}", self.name(*id))),
        }
    }

    fn nested<'b>(&self, action: &'b Action) -> Show<'b>
    where
        Self: 'b,
    {
        Show {
            action,
            states: self.states,
        }
    }
}

impl fmt::Display for Show<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.action {
            Action::Chord(c) => quoted(f, &c.to_string()),
            Action::Sequence(items) | Action::Multitap(items) => {
                let multitap = matches!(self.action, Action::Multitap(_));
                f.write_str(if multitap { "{ multitap = [" } else { "[" })?;
                for (i, a) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{}", self.nested(a))?;
                }
                f.write_str(if multitap { "] }" } else { "]" })
            }
            Action::Bind(c) => {
                f.write_str("{ bind = ")?;
                quoted(f, &c.to_string())?;
                f.write_str(" }")
            }
            Action::Sleep(d) => write!(f, "{{ sleep_ms = {} }}", d.as_millis()),
            Action::Text(v) => {
                f.write_str("{ text = ")?;
                self.text(f, v)?;
                f.write_str(" }")
            }
            Action::Unicode(v) => {
                f.write_str("{ unicode = ")?;
                self.text(f, v)?;
                f.write_str(" }")
            }
            Action::Ignore => f.write_str("\"ignore\""),
            Action::Pass => f.write_str("\"pass\""),
            Action::Launcher => f.write_str("\"launcher\""),
            Action::Set { var, value } => {
                f.write_str("{ set = ")?;
                quoted(f, self.name(*var))?;
                f.write_str(", value = ")?;
                match value {
                    SetValue::Literal(StateValue::Bool(b)) => write!(f, "{b}")?,
                    SetValue::Literal(StateValue::Str(s)) if s.starts_with('$') => {
                        quoted(f, &format!("${s}"))?
                    }
                    SetValue::Literal(StateValue::Str(s)) => quoted(f, s)?,
                    SetValue::State(id) => quoted(f, &format!("${}", self.name(*id)))?,
                }
                f.write_str(" }")
            }
            Action::Latch { var, on, off, then } => {
                f.write_str("{ latch = ")?;
                quoted(f, self.name(*var))?;
                write!(
                    f,
                    ", on = {}, off = {}, then = \"{then}\" }}",
                    self.nested(on),
                    self.nested(off)
                )
            }
            Action::Exec(argv) => {
                f.write_str("{ exec = [")?;
                for (i, a) in argv.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    quoted(f, a)?;
                }
                f.write_str("] }")
            }
            Action::Builtin(b) => write!(f, "{{ builtin = \"{b}\" }}"),
            Action::Notify(s) => {
                f.write_str("{ notify = ")?;
                quoted(f, s)?;
                f.write_str(" }")
            }
        }
    }
}

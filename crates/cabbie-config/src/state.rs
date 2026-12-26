//! State variables (keys.md, State), declared in `settings.toml`.

use std::fmt;
use std::sync::Arc;

/// Index of a declared state variable. The engine keeps runtime values in a
/// slice indexed by [`StateId::index`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct StateId(pub(crate) u16);

impl StateId {
    /// Position in [`States::iter`] and in [`States::defaults`].
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A state variable's value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum StateValue {
    Bool(bool),
    Str(Arc<str>),
}

impl StateValue {
    /// The value's kind.
    pub fn kind(&self) -> StateKind {
        match self {
            Self::Bool(_) => StateKind::Bool,
            Self::Str(_) => StateKind::Str,
        }
    }
}

impl fmt::Display for StateValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(b) => write!(f, "{b}"),
            Self::Str(s) => write!(f, "{s:?}"),
        }
    }
}

/// Whether a variable holds a bool or a string.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StateKind {
    Bool,
    Str,
}

impl StateKind {
    pub(crate) fn describe(self) -> &'static str {
        match self {
            Self::Bool => "a boolean",
            Self::Str => "a string",
        }
    }
}

named_enum! {
    /// When a variable goes back to its default on its own.
    pub enum Reset {
        /// Whenever the focused wm_class changes.
        AppChange = "app_change",
        /// After the next key press that does not set it again (one-shot).
        NextKey = "next_key",
    }
}

/// One declared variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateDecl {
    pub(crate) name: String,
    pub(crate) default: StateValue,
    pub(crate) reset: Option<Reset>,
}

impl StateDecl {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn default(&self) -> &StateValue {
        &self.default
    }

    pub fn kind(&self) -> StateKind {
        self.default.kind()
    }

    /// `None` when the variable never resets on its own.
    pub fn reset(&self) -> Option<Reset> {
        self.reset
    }
}

/// Every declared variable, in declaration (name) order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct States(pub(crate) Vec<StateDecl>);

impl States {
    /// The variable named `name`.
    pub fn find(&self, name: &str) -> Option<StateId> {
        self.0
            .iter()
            .position(|d| d.name == name)
            .map(|i| StateId(i as u16))
    }

    /// The declaration of `id`.
    pub fn get(&self, id: StateId) -> &StateDecl {
        &self.0[id.index()]
    }

    /// Every declaration with its id.
    pub fn iter(&self) -> impl Iterator<Item = (StateId, &StateDecl)> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, d)| (StateId(i as u16), d))
    }

    /// The number of variables.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether no variables are declared.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every variable's default, indexed by [`StateId::index`]: the initial
    /// runtime state.
    pub fn defaults(&self) -> Vec<StateValue> {
        self.0.iter().map(|d| d.default.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states() -> States {
        States(vec![
            StateDecl {
                name: "deadkey".into(),
                default: StateValue::Str("".into()),
                reset: Some(Reset::NextKey),
            },
            StateDecl {
                name: "enter_rename".into(),
                default: StateValue::Bool(true),
                reset: Some(Reset::AppChange),
            },
        ])
    }

    #[test]
    fn lookup_by_name_and_id() {
        let s = states();
        let id = s.find("enter_rename").unwrap();
        assert_eq!(id.index(), 1);
        assert_eq!(s.get(id).kind(), StateKind::Bool);
        assert_eq!(s.get(id).reset(), Some(Reset::AppChange));
        assert_eq!(s.find("nope"), None);
        assert_eq!(s.len(), 2);
        assert!(!s.is_empty());
        assert_eq!(
            s.iter()
                .map(|(i, d)| (i.index(), d.name()))
                .collect::<Vec<_>>(),
            [(0, "deadkey"), (1, "enter_rename")]
        );
    }

    #[test]
    fn defaults_are_indexed_by_id() {
        let d = states().defaults();
        assert_eq!(d, [StateValue::Str("".into()), StateValue::Bool(true)]);
    }

    #[test]
    fn values_display_and_kind() {
        assert_eq!(StateValue::Bool(false).to_string(), "false");
        assert_eq!(StateValue::Str("a\"b".into()).to_string(), "\"a\\\"b\"");
        assert_eq!(StateValue::Str("x".into()).kind(), StateKind::Str);
        assert_eq!(Reset::from_name("next_key"), Some(Reset::NextKey));
        assert_eq!(Reset::from_name("never"), None);
    }
}

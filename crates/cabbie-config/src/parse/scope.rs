//! Name resolution while parsing: groups and state variables.
//!
//! A name can be found, missing (an error at the reference), or broken: it
//! was declared but its declaration had errors, which are already reported,
//! so the reference fails without a second error.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::error::Diag;
use crate::pattern::{Group, Groups};
use crate::state::{StateId, StateKind};

pub(crate) enum Lookup<T> {
    Found(T),
    Missing,
    Broken,
}

/// Resolves `@group` references.
pub(crate) trait GroupLookup {
    /// Looks up `name` (without `@`), referenced at byte `offset`.
    fn lookup(&mut self, d: &mut Diag<'_>, name: &str, offset: usize) -> Lookup<Arc<Group>>;
}

/// The groups from `groups.toml`, after it has been parsed.
#[derive(Debug, Default)]
pub(crate) struct GroupTable {
    pub(crate) groups: Groups,
    /// Groups declared with errors.
    pub(crate) broken: BTreeSet<String>,
    /// `groups.toml` could not be parsed, so no name is known to be missing.
    pub(crate) poisoned: bool,
}

impl GroupLookup for GroupTable {
    fn lookup(&mut self, _: &mut Diag<'_>, name: &str, _: usize) -> Lookup<Arc<Group>> {
        if let Some(g) = self.groups.get(name) {
            Lookup::Found(g.clone())
        } else if self.poisoned || self.broken.contains(name) {
            Lookup::Broken
        } else {
            Lookup::Missing
        }
    }
}

/// The state variables declared in `settings.toml`.
#[derive(Debug, Default)]
pub(crate) struct StateTable {
    pub(crate) found: BTreeMap<String, (StateId, StateKind)>,
    pub(crate) broken: BTreeSet<String>,
    pub(crate) poisoned: bool,
}

impl StateTable {
    pub(crate) fn lookup(&self, name: &str) -> Lookup<(StateId, StateKind)> {
        if let Some(&found) = self.found.get(name) {
            Lookup::Found(found)
        } else if self.poisoned || self.broken.contains(name) {
            Lookup::Broken
        } else {
            Lookup::Missing
        }
    }
}

/// What a `when` clause or an action may refer to.
pub(crate) struct Scope<'a> {
    pub(crate) groups: &'a mut dyn GroupLookup,
    pub(crate) states: &'a StateTable,
}

/// Whether `name` is a valid group or state variable name: ASCII letters,
/// digits and `_`, not starting with a digit.
pub(crate) fn is_identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers() {
        for ok in ["a", "_", "enter_rename", "Browsers2", "_x9"] {
            assert!(is_identifier(ok), "{ok}");
        }
        for bad in ["", "9a", "a-b", "a b", "@a", "é", "a.b"] {
            assert!(!is_identifier(bad), "{bad}");
        }
    }
}

//! What a menu shows, decided before anything is measured or drawn.
use std::fmt::Debug;

use super::field::{Field, Secret};
use super::head::Head;

/// What choosing a row does in some program, and with it what else is that
/// program's own in its menus.
pub trait Acts: Clone + Debug + PartialEq + 'static {
    /// What its menus can have above their rows ([`super::head::NoHead`]:
    /// nothing).
    type Head: Head<Self>;
    /// A title's picture.
    type Art: Clone + Debug + Default + PartialEq + 'static;

    /// If this takes a password first: of how many letters at least. Choosing
    /// it then opens a field for that.
    fn asks(&self) -> Option<usize> {
        None
    }

    /// This, with the password that was typed.
    fn answered(&self, _password: Secret) -> Self {
        self.clone()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mark {
    #[default]
    None,
    Check,
    Dot,
}

/// Where a submenu's rows come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source<A: Acts> {
    Rows(Vec<Row<A>>),
    /// Rows with something above them.
    Headed(A::Head, Vec<Row<A>>),
    /// Ask the program for this submenu.
    Ask(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row<A: Acts> {
    Separator,
    /// Without an `act` it cannot be chosen, and is drawn dimmed.
    Item { label: String, keys: String, mark: Mark, act: Option<A> },
    Submenu { label: String, source: Source<A> },
    /// Something to read, not to choose. Without a value it is a remark.
    Info { label: String, value: String },
    /// These three leave the menu open.
    Choice { label: String, note: String, mark: Mark, act: A },
    Switch { label: String, on: bool, act: Option<A> },
    Network { label: String, note: String, waves: u8, locked: bool, mark: Mark, act: A },
    Field(Field<A>),
}

impl<A: Acts> Row<A> {
    pub fn label(&self) -> &str {
        match self {
            Row::Separator | Row::Field(_) => "",
            Row::Choice { label, .. } | Row::Switch { label, .. } | Row::Network { label, .. } => label,
            Row::Item { label, .. } | Row::Submenu { label, .. } | Row::Info { label, .. } => label,
        }
    }

    /// Whether the pointer and the arrow keys stop on it.
    pub fn live(&self) -> bool {
        match self {
            Row::Separator | Row::Info { .. } | Row::Field(_) => false,
            Row::Item { act, .. } | Row::Switch { act, .. } => act.is_some(),
            Row::Submenu { .. } | Row::Choice { .. } | Row::Network { .. } => true,
        }
    }

    pub fn note(label: &str) -> Self {
        Row::Item { label: label.into(), keys: String::new(), mark: Mark::None, act: None }
    }
}

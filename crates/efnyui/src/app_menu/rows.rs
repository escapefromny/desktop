//! What is in a program's one menu: each of its menus as a flyout, and what is
//! in the first one, which has the program's own name, under them.
use gpui::{Action, OwnedMenu, OwnedMenuItem};

use crate::menu::head::NoHead;
use crate::menu::rows::{Acts, Mark, Row, Source};

/// The action of this number in [`Rows::actions`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice(pub usize);

impl Acts for Choice {
    type Head = NoHead;
    type Art = ();
}

/// Tells of an action whether it can be done now, and its shortcut.
pub type Ask<'a> = &'a dyn Fn(&dyn Action) -> (bool, String);

#[derive(Default)]
pub struct Rows {
    pub actions: Vec<Box<dyn Action>>,
}

impl Rows {
    pub fn of(&mut self, menus: &[OwnedMenu], ask: Ask<'_>) -> Vec<Row<Choice>> {
        let Some((own, others)) = menus.split_first() else { return vec![] };
        let mut rows: Vec<_> = others.iter().map(|menu| self.menu(menu, ask)).collect();
        if !rows.is_empty() && !own.items.is_empty() {
            rows.push(Row::Separator);
        }
        rows.extend(self.items(&own.items, ask));
        rows
    }

    fn menu(&mut self, menu: &OwnedMenu, ask: Ask<'_>) -> Row<Choice> {
        if menu.disabled {
            return Row::note(&menu.name);
        }
        Row::Submenu { label: menu.name.to_string(), source: Source::Rows(self.items(&menu.items, ask)) }
    }

    fn items(&mut self, items: &[OwnedMenuItem], ask: Ask<'_>) -> Vec<Row<Choice>> {
        let rows = items.iter().filter_map(|item| match item {
            OwnedMenuItem::Separator => Some(Row::Separator),
            OwnedMenuItem::Submenu(menu) => Some(self.menu(menu, ask)),
            // macOS fills these.
            OwnedMenuItem::SystemMenu(_) => None,
            OwnedMenuItem::Action { name, action, checked, disabled, .. } => {
                let (can, keys) = ask(action.as_ref());
                let act = (can && !disabled).then(|| {
                    self.actions.push(action.boxed_clone());
                    Choice(self.actions.len() - 1)
                });
                let mark = if *checked { Mark::Check } else { Mark::None };
                Some(Row::Item { label: name.clone(), keys, mark, act })
            }
        });
        rows.collect()
    }
}

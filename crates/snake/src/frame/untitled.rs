//! Untitled menus (gtk4-inject-r2 F2): a source menu with no title of its
//! own is never a top-level of the bar and is never labelled with the
//! app's name. Each of its sections goes to a frame menu instead,
//! appended there after a separator, its items in order with their
//! sources and provenance.
//!
//! A menu is untitled when its source says so (`MenuRole::Untitled`: a
//! harvested menu's items with no role, `resolve::split`; the gtk4-menus
//! module's `x-efny-role` = `untitled`, and its primary menu, marked
//! `app`, once `split` as the harvest's is), or when it is not tagged
//! with a frame menu and its label, mnemonics stripped, is empty or just
//! the app's name (a GTK3 menu button with no title, an exported or
//! curated menu named for the app), or when its source gives it no role
//! and its label only says what a menu button is ([`BUTTON_NAMES`]: the
//! tooltip "Main Menu"). A labelled menu that maps to no role
//! stays an app menu of its own (`other:N`), as before.
//!
//! Before rule 1, dedupe has already moved each standard command's
//! winning item to the frame's place for it, from the direct children of
//! any menu (`dedupe`; by action in any scope, or by keystroke and
//! label), and dropped true duplicates of it. Then:
//!
//! 1. Item by item (gtk4-inject-r4 H): an item run by an app-level
//!    standard action, at any depth, leaves its section for the frame's
//!    place for that command: About, Preferences, Quit and Check for
//!    Updates (an `app.` action: `app.about`, `app.settings`…; RB2-3) to AppName, Keyboard
//!    Shortcuts and Help (an `app.` or `win.` action, the scopes of the
//!    standard names, `actions::standard`: GTK's own
//!    `win.show-help-overlay`) to Help. When the frame shows that command
//!    already, the item is left out: each shows once. A submenu or a
//!    section this empties goes; a submenu it takes nothing from stays,
//!    whatever it holds (a lazily served one has no children read when
//!    the frame is built). No menu goes anywhere whole: an
//!    app's primary menu is its whole menu folded into one button, not an
//!    app menu.
//!
//! Each remaining section is then placed on its own:
//!
//! 2. to 4. The section's items vote (`votes`: accelerator, action name,
//!    state; one vote per item). The role with the most votes wins. A tie
//!    goes to View: the conservative place, where no signal also goes.
//! 5. No votes: View.

use std::collections::HashMap;

use super::keys::{
    item_action_key, normalize_label, ABOUT, CLOSE_WINDOW, COPY, CUT, FULLSCREEN, HELP, PASTE,
    PREFERENCES, QUIT, REDO, SELECT_ALL, SHORTCUTS, UNDO, UPDATES,
};
use super::roles::Role;
use super::votes::{votes, Vote};
use crate::menu::{Item, Kind, MenuRole};

/// The frame menu a section goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    App,
    Menu(Role),
}

/// Why an item or a section went where it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// Dedupe: the item is the app's for this standard command and took
    /// the frame's place for it.
    Slot(&'static str),
    /// Rule 1: an app-level command, moved to the frame's place for it.
    AppCommand(&'static str),
    /// Rule 1: an app-level command the frame shows already: left out.
    Shown(&'static str),
    /// Rules 2 to 4: one role had the most votes.
    Majority,
    /// Rules 2 to 4: two or more roles had the most votes: View.
    Tie,
    /// Rule 5: no item voted: View.
    NoSignal,
}

impl Reason {
    pub(crate) fn describe(self) -> String {
        match self {
            Reason::Slot(key) => format!("the frame's place for {key}"),
            Reason::AppCommand(key) => format!("rule 1, the app's {key}"),
            Reason::Shown(key) => format!("rule 1, the app's {key}, shown already: left out"),
            Reason::Majority => "majority".into(),
            Reason::Tie => "tie, so View".into(),
            Reason::NoSignal => "no votes, so View".into(),
        }
    }

    /// Whether this is a section's placement (rules 2 to 5), not one
    /// item's.
    pub(crate) fn is_vote(self) -> bool {
        matches!(self, Reason::Majority | Reason::Tie | Reason::NoSignal)
    }
}

/// Where one untitled section, or one item taken out of an untitled
/// menu, went, and why (for `snake dump --placements`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placement {
    /// Which untitled menu of the source, counted from 0, its provenance,
    /// and whether it is (from) the app's primary menu.
    pub(crate) menu: usize,
    pub(crate) provenance: String,
    pub(crate) primary: bool,
    /// The section's items' labels, as placed (after dedupe and rule 1),
    /// or the one item's.
    pub(crate) items: Vec<String>,
    pub(crate) target: Target,
    pub(crate) reason: Reason,
    pub(crate) votes: Vec<Vote>,
}

impl Placement {
    fn new(menu: &Item, index: usize, items: Vec<String>, target: Target, reason: Reason) -> Self {
        let primary = menu.role == Some(MenuRole::Untitled { primary: true });
        Placement {
            menu: index,
            provenance: menu.provenance.clone(),
            primary,
            items,
            target,
            reason,
            votes: vec![],
        }
    }
}

/// What a menu button is called when it is not named for what it holds, as
/// `normalize_label` gives it. English only: in another language such a
/// menu is known by its role, if its source gives one.
const BUTTON_NAMES: &[&str] = &["menu", "main menu", "primary menu", "application menu"];

/// Whether the source menu `menu` is untitled for an app named `app_name`.
pub(crate) fn is_untitled(menu: &Item, app_name: &str) -> bool {
    match menu.role {
        Some(MenuRole::Untitled { .. }) => true,
        None | Some(MenuRole::Own) => {
            let label = normalize_label(&menu.label);
            let button = menu.role.is_none() && BUTTON_NAMES.contains(&label.as_str());
            label.is_empty() || button || label == normalize_label(app_name)
        }
        // A tag naming a frame menu decides.
        Some(_) => false,
    }
}

/// The frame menu that holds the frame's place for a standard command.
pub(crate) fn slot_target(key: &str) -> Target {
    match key {
        ABOUT | UPDATES | PREFERENCES | QUIT => Target::App,
        CLOSE_WINDOW => Target::Menu(Role::File),
        UNDO | REDO | CUT | COPY | PASTE | SELECT_ALL => Target::Menu(Role::Edit),
        FULLSCREEN => Target::Menu(Role::View),
        _ => Target::Menu(Role::Help),
    }
}

/// Rule 1's command for `item`: the canonical key of its action when that
/// is an app-level standard command in an app-level scope (About,
/// Preferences, Quit: `app.`; Keyboard Shortcuts, Help: `app.` or
/// `win.`). The scope is all of the name before its last `.`, so the
/// module's `win.efny.doc.help` (a document's) is none.
pub(crate) fn app_command(item: &Item) -> Option<&'static str> {
    let (scope, _) = item.action_name()?.rsplit_once('.')?;
    let key = item_action_key(item)?;
    let app_level = match key {
        ABOUT | UPDATES | PREFERENCES | QUIT => scope == "app",
        SHORTCUTS | HELP => scope == "app" || scope == "win",
        _ => false,
    };
    app_level.then_some(key)
}

/// Rule 1 for the untitled menu `menu` (the `index`th of its source), as
/// dedupe `kept` its items: each item `app_command` names, at any depth,
/// leaves it for the frame's place (`claimed`, which gets it unless it
/// has that command already). `slots` are the commands dedupe moved out
/// of this menu, in order. Both go in `trace`; what is left is returned.
pub(crate) fn rule_1(
    menu: &Item,
    kept: Vec<Item>,
    index: usize,
    slots: &[&'static str],
    claimed: &mut HashMap<&'static str, Item>,
    trace: &mut Vec<Placement>,
) -> Vec<Item> {
    for &key in slots {
        let label = claimed
            .get(key)
            .map(|i| i.label.clone())
            .unwrap_or_default();
        trace.push(Placement::new(
            menu,
            index,
            vec![label],
            slot_target(key),
            Reason::Slot(key),
        ));
    }
    let mut taken = vec![];
    let rest = take_app_commands(kept, &mut taken);
    for (key, item) in taken {
        let reason = match claimed.contains_key(key) {
            true => Reason::Shown(key),
            false => Reason::AppCommand(key),
        };
        trace.push(Placement::new(
            menu,
            index,
            vec![item.label.clone()],
            slot_target(key),
            reason,
        ));
        claimed.entry(key).or_insert(item);
    }
    rest
}

/// `items` without the leaves `app_command` names (into `out`, in
/// order), at any depth; a submenu this left with no item goes too. A
/// submenu it took nothing from stays, whatever it holds: a lazily
/// served one (a GMenuModel's nested submenu, a dbusmenu submenu not
/// primed yet) has no children read yet (R4-1).
pub(crate) fn take_app_commands(items: Vec<Item>, out: &mut Vec<(&'static str, Item)>) -> Vec<Item> {
    let mut rest = vec![];
    for mut item in items {
        if item.kind == Kind::Submenu {
            let before = out.len();
            item.children = take_app_commands(std::mem::take(&mut item.children), out);
            if out.len() > before && item.children.iter().all(Item::is_separator) {
                continue;
            }
        } else if let Some(key) = app_command(&item) {
            out.push((key, item));
            continue;
        }
        rest.push(item);
    }
    rest
}

/// The sections of the untitled menu `menu` (the `index`th of its
/// source), as dedupe and rule 1 left its items (`kept`): each with its
/// target and why.
pub(crate) fn place(menu: &Item, kept: &[Item], index: usize) -> Vec<(Vec<Item>, Placement)> {
    let mut out = vec![];
    for section in kept.split(Item::is_separator).filter(|s| !s.is_empty()) {
        let votes = votes(section);
        let (target, reason) = decide(&votes);
        let items = section.iter().map(|i| i.label.clone()).collect();
        let placement = Placement {
            votes,
            ..Placement::new(menu, index, items, target, reason)
        };
        out.push((section.to_vec(), placement));
    }
    out
}

/// Rules 2 to 5 for a section's votes.
pub(crate) fn decide(votes: &[Vote]) -> (Target, Reason) {
    let count = |r: Role| votes.iter().filter(|v| v.role == r).count();
    let Some(best) = votes.iter().map(|v| count(v.role)).max() else {
        return (Target::Menu(Role::View), Reason::NoSignal);
    };
    let mut tied: Vec<Role> = votes
        .iter()
        .map(|v| v.role)
        .filter(|r| count(*r) == best)
        .collect();
    tied.sort();
    tied.dedup();
    match tied.as_slice() {
        [one] => (Target::Menu(*one), Reason::Majority),
        _ => (Target::Menu(Role::View), Reason::Tie),
    }
}

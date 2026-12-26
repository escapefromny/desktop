//! A harvested menu as the frame takes it (B1-6): merged by role item by
//! item, not as one block.
//!
//! A GTK4 app's primary (hamburger) menu mixes commands of every role in
//! one unlabelled menu: Nautilus's holds New Window and New Tab, Undo and
//! Redo, then Preferences, Keyboard Shortcuts, Help and About. Given to
//! the frame whole, the menu would get one role by majority and every
//! command not claimed by a frame slot would land there (Nautilus's New
//! Window and New Tab in Help). So each item gets its own role: from its
//! action name (the frame's role table), else the role most of its
//! section's items have (the app groups related commands in a section),
//! the first such role on a tie, else the role every item of the menu
//! that has one shares (Nautilus's view options: Show Hidden Files is a
//! View command, so its Visible Columns and Captions are too). Items with
//! none of these go to an untitled menu (`MenuRole::Untitled`, primary
//! when the harvested menu is the app's primary menu), which the frame
//! never shows as a menu of its own: its app-level commands go to their
//! places one by one (rule 1), and it places each of its sections by
//! vote (`frame::untitled`, gtk4-inject-r2 F2; such a menu used to be
//! labelled with the app's name, a second AppName menu on the bar). A
//! primary menu is never merged into AppName whole (gtk4-inject-r4 H).
//! The app's sections stay separated within each frame menu.
//!
//! The gtk4-menus module's primary menu, marked `x-efny-role` = `app`, is
//! split here too (`exported::marked_menus`), so the same menu gives the
//! same frame whether the harvest read it or the module exported it.
//!
//! A menu whose entries are all labelled submenus (a menu bar's model)
//! gives each submenu to the frame as a menu of its own, whose role the
//! frame detects from its actions, then its label; a lazily served one
//! (the module's, children unread) stays an entry of an untitled menu.

use std::collections::HashSet;

use crate::frame::roles::{action_role, tag, Role, MERGE_ROLES};
use crate::frame::tidy;
use crate::frame::untitled::take_app_commands;
use crate::menu::{Item, Kind, MenuRole, Source};

/// The frame's source menus for one harvested menu, whose `items` are
/// separator-delimited sections; `primary` when it is the app's primary
/// menu. `from` is their provenance.
pub(crate) fn split(items: Vec<Item>, primary: bool, from: &str) -> Vec<Item> {
    let content = || items.iter().filter(|i| !i.is_separator());
    if content().next().is_none() {
        return vec![];
    }
    if content().all(|i| i.kind == Kind::Submenu) {
        return menu_bar(items, primary, from);
    }
    let items = match primary {
        true => lift_app_commands(items),
        false => items,
    };
    let content = || items.iter().filter(|i| !i.is_separator());
    // One bucket per frame role, then one for items with none.
    let mut buckets: Vec<Vec<Item>> = vec![vec![]; MERGE_ROLES.len() + 1];
    let whole = sole_role(content().map(role_of));
    for section in sections(items) {
        let roles: Vec<Option<Role>> = section.iter().map(role_of).collect();
        let fallback = majority(&roles).or(whole);
        for (item, role) in section.into_iter().zip(roles) {
            buckets[bucket(role.or(fallback))].push(item);
        }
        for b in &mut buckets {
            b.push(Item::separator());
        }
    }
    let mut out = vec![];
    for (i, items) in buckets.into_iter().enumerate() {
        let items = tidy(items);
        if items.is_empty() {
            continue;
        }
        let menu = match MERGE_ROLES.get(i) {
            Some(&role) => Item::submenu(role.english(), items).with_role(tag(role)),
            None => Item::submenu("", items).with_role(MenuRole::Untitled { primary }),
        };
        out.push(menu.with_provenance(from));
    }
    out
}

/// A primary menu's `items` with the app-level commands nested in its
/// submenus (rule 1's, `frame::untitled::app_command`) taken out to a
/// section of their own after the rest, and a submenu that left empty
/// dropped. Rule 1 covers every item of a primary menu (gtk4-inject-r4
/// H), but dedupe and rule 1 see only a menu's direct children, and only
/// untitled menus get rule 1: nested in a submenu given a role here (a
/// Help submenu holding Help and About), such a command would stay
/// buried, and the frame's Help show twice (R4-3). Out here it is a
/// direct child, which dedupe moves to the frame's place for it. After
/// the menu's own items, it does not change their sections' roles, nor
/// win over a direct child for the same command.
fn lift_app_commands(items: Vec<Item>) -> Vec<Item> {
    let mut lifted = vec![];
    let mut out = vec![];
    for item in items {
        match item.kind {
            Kind::Submenu => out.extend(take_app_commands(vec![item], &mut lifted)),
            _ => out.push(item),
        }
    }
    if !lifted.is_empty() {
        out.push(Item::separator());
        out.extend(lifted.into_iter().map(|(_, item)| item));
    }
    out
}

/// A menu bar's model (every entry a submenu): each submenu a menu of
/// its own. A lazily served one (the gtk4-menus module's nested
/// submenus: an id, no children read on focus) has no items to make a
/// menu of, nor actions to detect its role by: it stays an entry of an
/// untitled menu, with the separators around it, placed by its section
/// (R4-2).
fn menu_bar(items: Vec<Item>, primary: bool, from: &str) -> Vec<Item> {
    let mut out = vec![];
    let mut lazy = vec![];
    for item in items {
        match item.kind {
            Kind::Submenu if item.children.is_empty() && !item.submenu_id.is_empty() => lazy.push(item),
            Kind::Submenu => out.push(item),
            _ => lazy.push(item),
        }
    }
    let lazy = tidy(lazy);
    if !lazy.is_empty() {
        out.push(Item::submenu("", lazy).with_role(MenuRole::Untitled { primary }).with_provenance(from));
    }
    out
}

/// The runs of items between separators.
fn sections(items: Vec<Item>) -> Vec<Vec<Item>> {
    let mut out = vec![vec![]];
    for item in items {
        if item.is_separator() {
            out.push(vec![]);
        } else {
            out.last_mut().expect("never empty").push(item);
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// An item's role: its action's, or for a submenu the role most of its
/// items have.
fn role_of(item: &Item) -> Option<Role> {
    match item.kind {
        Kind::Item => item.action_name().and_then(action_role),
        Kind::Submenu => majority(&item.children.iter().map(role_of).collect::<Vec<_>>()),
        _ => None,
    }
}

/// The role most often present in `roles`; the first to reach that count
/// in order on a tie; None when none has a role.
fn majority(roles: &[Option<Role>]) -> Option<Role> {
    let count = |r: Role| roles.iter().filter(|x| **x == Some(r)).count();
    let best = roles.iter().flatten().map(|r| count(*r)).max()?;
    roles.iter().flatten().copied().find(|r| count(*r) == best)
}

/// The one role all of `roles` that have one share, if they share one.
fn sole_role(roles: impl Iterator<Item = Option<Role>>) -> Option<Role> {
    let mut found = None;
    for role in roles.flatten() {
        if found.is_some_and(|f| f != role) {
            return None;
        }
        found = Some(role);
    }
    found
}

fn bucket(role: Option<Role>) -> usize {
    role.and_then(|r| MERGE_ROLES.iter().position(|m| *m == r))
        .unwrap_or(MERGE_ROLES.len())
}

/// `items` without the leaves an earlier menu already showed (`seen`: each
/// action with its target), at any depth: an app that shows one command
/// in two of its menus (Papers' Help in its start and document menus) gets
/// it once.
pub(crate) fn drop_seen(
    items: Vec<Item>,
    seen: &mut HashSet<(String, Option<String>)>,
) -> Vec<Item> {
    let mut out = vec![];
    for mut item in items {
        if item.kind == Kind::Submenu {
            item.children = drop_seen(std::mem::take(&mut item.children), seen);
            if item.children.iter().all(Item::is_separator) {
                continue;
            }
        } else if let Some(key) = action_key(&item) {
            if !seen.insert(key) {
                continue;
            }
        }
        out.push(item);
    }
    out
}

fn action_key(item: &Item) -> Option<(String, Option<String>)> {
    item.sources.iter().find_map(|s| match s {
        Source::GtkAction { name, target } => Some((name.clone(), target.clone())),
        Source::AtspiAction { name } => Some((name.clone(), None)),
        _ => None,
    })
}

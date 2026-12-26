//! Hand-built GtkPopoverMenus (G1-2). A GtkPopoverMenu that an app fills
//! itself (`gtk_container_add` per page, `submenu` child property, as in
//! GTK3's GtkPopoverMenu docs) lists every page of its stack directly
//! under the popover, with no stack node (dumped headlessly). The pages
//! carry identical states whichever is visible, and a submenu opener is a
//! button like any item; neither its target page nor a page switch can be
//! seen over AT-SPI.
//!
//! So the pages are linked up front, or the popover is not read:
//! - the first page is the main one (GTK names the first page added
//!   "main");
//! - every other page must start with GTK's back button, directly under
//!   the page, labelled like exactly one plain item on another page: its
//!   opener (the convention GTK itself follows for model menus,
//!   `gtk_menu_section_box_new_submenu`);
//! - every page must be reached from the main page through its openers
//!   (an opener on its own page, or a cycle, is not).
//!
//! The opener becomes a submenu (not clickable) holding its page's items,
//! the back buttons are left out, and nothing is ever clicked to navigate:
//! items run while their page is hidden. Any page that does not link up
//! makes the whole popover `Unlinked`: its openers could not be told from
//! items, and listing them would report navigation as an action.

use super::page::{read_page, Page};
use super::scope::{soft, Scope};
use super::types::{Gtk3Item, ItemKind};
use super::MenuTree;
use crate::atspi::{CallError, NodeRef};

/// What a hand-built popover turned out to be.
#[derive(Debug)]
pub(crate) enum HandBuilt {
    /// Its items, submenus attached.
    Menu(Vec<Gtk3Item>),
    /// The main page is not a menu: a widget popover.
    NotMenu,
    /// A page that cannot be linked to its opener.
    Unlinked(String),
}

/// Reads `pages` (two or more, in order) of one popover.
pub(crate) async fn read_pages<T: MenuTree>(
    tree: &T,
    pages: &[NodeRef],
    scope: &mut Scope,
) -> Result<HandBuilt, CallError> {
    let main = match read_page(tree, &pages[0], false, scope).await? {
        Page::Menu(items) => items,
        _ => return Ok(HandBuilt::NotMenu),
    };
    let mut read = vec![main];
    let mut backs = vec![String::new()];
    for page in &pages[1..] {
        match read_page(tree, page, true, scope).await? {
            Page::OnSubmenu { back, items } => {
                read.push(items);
                backs.push(soft(tree.name(&back).await)?.trim().to_string());
            }
            _ => return Ok(unlinked(page, "does not start with a back button")),
        }
    }
    // opener[q]: (page, index) of the item that opens page q.
    let mut opener = vec![None; pages.len()];
    for q in 1..pages.len() {
        let label = backs[q].as_str();
        let found: Vec<(usize, usize)> = read
            .iter()
            .enumerate()
            .flat_map(|(p, items)| {
                items
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| it.kind == ItemKind::Action && it.label.trim() == label)
                    .map(move |(i, _)| (p, i))
            })
            .collect();
        match found.as_slice() {
            [one] if !opener.contains(&Some(*one)) => opener[q] = Some(*one),
            _ => return Ok(unlinked(&pages[q], "has no single opener")),
        }
    }
    let mut placed = vec![false; pages.len()];
    placed[0] = true;
    let items = assemble(0, &mut read, &opener, &mut placed);
    match placed.iter().position(|p| !p) {
        None => Ok(HandBuilt::Menu(items)),
        Some(q) => Ok(unlinked(&pages[q], "is not reached from the main page")),
    }
}

/// Page `page`'s items, each opener holding its page's items.
fn assemble(
    page: usize,
    read: &mut [Vec<Gtk3Item>],
    opener: &[Option<(usize, usize)>],
    placed: &mut [bool],
) -> Vec<Gtk3Item> {
    let mut items = std::mem::take(&mut read[page]);
    for q in 0..opener.len() {
        if let Some((p, i)) = opener[q] {
            if p == page && !placed[q] {
                placed[q] = true;
                items[i].kind = ItemKind::Submenu(assemble(q, read, opener, placed));
            }
        }
    }
    items
}

fn unlinked(page: &NodeRef, why: &str) -> HandBuilt {
    HandBuilt::Unlinked(format!("page {page} {why}"))
}

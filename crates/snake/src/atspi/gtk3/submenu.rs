//! Popover submenus. A GtkPopoverMenu's GtkStack exposes only its visible
//! page, so a submenu's items are not in the tree and its opener is a
//! button like any item (verified headlessly). When a click switched the
//! popover's page, the clicked item was an opener: the new page is read as
//! its submenu (kept in the cache, so the next `menus` shows it, and carried
//! over the re-read of `focus_in`), and the page's back button is clicked to
//! put the popover back on its main page. Nothing in the app runs; the
//! popover is never shown.
//!
//! That back click is the only click G1 makes on its own, so the button
//! must be GTK's: first and directly under the page, and labelled like the
//! opener (`gtk_menu_section_box_new_submenu` binds the back button's text
//! to the submenu's label). Anything else (say, a popover that swapped its
//! content after a click) is not clicked: the entry is dropped and the
//! popover left as it is (G1-3).

use super::cache::{find_mut, Entry};
use super::page::{pick_click, read_page, Page};
use super::scope::Scope;
use super::types::{Gtk3Item, ItemKind, MenuOrigin};
use super::{Gtk3Error, MenuTree};
use crate::atspi::{AtspiError, CallError, NodeRef};

/// Called after `item` (of menu `menu_i`) was clicked, with the window's
/// slot. True when it was a submenu opener. `click` logs an error from
/// here and drops the entry; it never reports it, since the item already
/// ran.
pub(super) async fn after_click<T: MenuTree>(
    tree: &T,
    slot: &mut Option<Entry>,
    menu_i: usize,
    item: &Gtk3Item,
    origin: &MenuOrigin,
) -> Result<bool, Gtk3Error> {
    let MenuOrigin::Popover {
        stack: Some(stack),
        page,
        ..
    } = origin
    else {
        return Ok(false);
    };
    let now = match visible(tree, stack).await {
        Ok(Some(now)) if &now == page => return Ok(false),
        Ok(Some(now)) => now,
        other => return drop_entry(slot, "the popover's stack", other.err()),
    };
    let (back, items) = match read_page(tree, &now, true, &mut Scope::new(&now)).await {
        Ok(Page::OnSubmenu { back, items }) => (back, items),
        Ok(_) => return drop_entry(slot, "an unexpected popover page", None),
        Err(e) => return drop_entry(slot, "the submenu page", Some(e)),
    };
    match tree.name(&back).await {
        Ok(label) if same_label(&label, &item.label) => {}
        Ok(label) => {
            let what = format!(
                "the new page's first button {label:?} is not {:?}'s back button; not clicked",
                item.label
            );
            return drop_entry(slot, &what, None);
        }
        Err(e) => return drop_entry(slot, "the back button's label", Some(e)),
    }
    if let Some(entry) = slot.as_mut() {
        learn(entry, menu_i, &item.node, items);
    }
    let restored = match go_back(tree, &back).await {
        Ok(()) => visible(tree, stack).await.ok().flatten().as_ref() == Some(page),
        Err(CallError::Transport(m)) => return Err(AtspiError::Bus(m).into()),
        Err(_) => false,
    };
    if !restored {
        // The next read finds the popover on a submenu page and skips it.
        drop_entry(slot, "the back button", None)?;
    }
    Ok(true)
}

/// The stack's single visible page, if it is this application's.
async fn visible<T: MenuTree>(tree: &T, stack: &NodeRef) -> Result<Option<NodeRef>, CallError> {
    let kids = tree.children(stack).await?;
    Ok(match kids.as_slice() {
        [only] if Scope::new(stack).owns(only) => Some(only.clone()),
        _ => None,
    })
}

/// GTK's back button shows the opener's label (never empty: `read_page`
/// takes no unnamed button as an item).
fn same_label(back: &str, opener: &str) -> bool {
    back.trim() == opener.trim()
}

async fn go_back<T: MenuTree>(tree: &T, back: &NodeRef) -> Result<(), CallError> {
    let list = tree.action_entries(back).await?;
    let index = pick_click(&list).ok_or_else(|| CallError::Other("back: no click".into()))?;
    match tree.do_action(back, index as i32).await? {
        true => Ok(()),
        false => Err(CallError::Other("back: refused".into())),
    }
}

/// Turns the opener into a submenu holding `items`.
fn learn(entry: &mut Entry, menu_i: usize, opener: &NodeRef, items: Vec<Gtk3Item>) {
    if let Some(menu) = entry.menus.get_mut(menu_i) {
        if let Some(it) = find_mut(&mut menu.items, &opener.path) {
            it.kind = ItemKind::Submenu(items);
        }
    }
}

/// Forgets the window (the click itself succeeded; a later read starts
/// fresh). A bus failure is still an error.
fn drop_entry(
    slot: &mut Option<Entry>,
    what: &str,
    err: Option<CallError>,
) -> Result<bool, Gtk3Error> {
    *slot = None;
    match err {
        Some(CallError::Transport(m)) => Err(AtspiError::Bus(m).into()),
        Some(e) => {
            println!("[gtk3] after click, {what} failed ({e}); cache dropped");
            Ok(false)
        }
        None => {
            println!("[gtk3] after click, {what}; cache dropped");
            Ok(false)
        }
    }
}

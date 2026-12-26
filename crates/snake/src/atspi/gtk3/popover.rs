//! Popovers of a GTK3 window: which panel is one (POPUP_FOR), which page
//! holds its items, and its title. Three shapes (all dumped headlessly):
//! - a plain popover: one child, its content;
//! - a GtkPopoverMenu built from a model (GtkMenuButton): one GtkStack
//!   child (PANEL) exposing only its visible page;
//! - a GtkPopoverMenu an app fills itself: every page directly under the
//!   popover (`pages.rs`).

use super::bars::Layout;
use super::page::{read_page, Page};
use super::pages::{read_pages, HandBuilt};
use super::read::ReadStats;
use super::scope::{soft, Scope};
use super::types::{parse_key_binding, role, Gtk3Item, Gtk3Menu, MenuOrigin, RELATION_POPUP_FOR};
use super::MenuTree;
use crate::atspi::{CallError, NodeRef};

/// What a frame-level panel pops up for.
pub(super) enum PopupFor {
    /// No POPUP_FOR relation: not a popover.
    Nothing,
    /// A widget of another application, or no target: a popover, but
    /// never this window's menu.
    Foreign,
    /// A widget of this application. The caller reads the popover only
    /// when that widget is a menu button (G1-8) in a bar (G1-11).
    Owner(NodeRef),
}

pub(super) async fn popover_owner<T: MenuTree>(
    tree: &T,
    panel: &NodeRef,
    scope: &Scope,
) -> Result<PopupFor, CallError> {
    let rels = tree.relations(panel).await?;
    let Some((_, targets)) = rels
        .into_iter()
        .find(|(kind, _)| *kind == RELATION_POPUP_FOR)
    else {
        return Ok(PopupFor::Nothing);
    };
    Ok(match targets.into_iter().next() {
        Some(owner) if scope.owns(&owner) => PopupFor::Owner(owner),
        _ => PopupFor::Foreign,
    })
}

/// A popover is a menu only when a menu button owns it, as for a GtkMenu
/// (G1-1): a popover on any other widget is that widget's (a
/// confirmation, a context menu acting on a selection), and is neither
/// read nor entered (G1-8). Its owner must be a menu button the walk
/// reached in a header bar, title bar or toolbar (G1-11).
pub(super) async fn owned_popover<T: MenuTree>(
    tree: &T,
    pop: &NodeRef,
    owner: &NodeRef,
    layout: &Layout,
    scope: &mut Scope,
    stats: &mut ReadStats,
) -> Result<Option<Gtk3Menu>, CallError> {
    if layout.role_of(owner) != Some(role::TOGGLE_BUTTON) {
        stats.popovers_unowned += 1;
        return Ok(None);
    }
    if !layout.in_bar(owner) {
        stats.popovers_outside_bars += 1;
        return Ok(None);
    }
    popover(tree, pop, owner, scope, stats).await
}

/// A popover menu, or None for a widget popover, a navigated one or a
/// hand-built one whose pages do not link up.
async fn popover<T: MenuTree>(
    tree: &T,
    popover: &NodeRef,
    owner: &NodeRef,
    scope: &mut Scope,
    stats: &mut ReadStats,
) -> Result<Option<Gtk3Menu>, CallError> {
    // Peek at the children without marking them seen: a plain popover's
    // children are its page's, which `read_page` admits.
    let kids = tree.children(popover).await?;
    let (items, stack, page) = match kids.as_slice() {
        [] => (None, None, popover.clone()),
        [only] => {
            let (stack, page) = model_stack(tree, popover, only, scope).await?;
            let items = match read_page(tree, &page, stack.is_some(), scope).await? {
                Page::Menu(items) => Some(items),
                Page::OnSubmenu { .. } => {
                    stats.popovers_navigated += 1;
                    println!("[gtk3] popover {popover} is on a submenu page; skipped");
                    return Ok(None);
                }
                Page::NotMenu => None,
            };
            (items, stack, page)
        }
        pages => {
            if !pages.iter().all(|p| scope.owns(p)) {
                stats.popovers_ignored += 1;
                return Ok(None);
            }
            scope.admit(pages.to_vec());
            let items = match read_pages(tree, pages, scope).await? {
                HandBuilt::Menu(items) => Some(items),
                HandBuilt::NotMenu => None,
                HandBuilt::Unlinked(why) => {
                    stats.popovers_unlinked += 1;
                    println!("[gtk3] hand-built popover {popover}: {why}; skipped");
                    return Ok(None);
                }
            };
            (items, None, pages[0].clone())
        }
    };
    let Some(items) = items else {
        stats.popovers_ignored += 1;
        return Ok(None);
    };
    menu(tree, popover, owner, items, stack, page)
        .await
        .map(Some)
}

/// A GtkStack (a PANEL with a single child: its visible page) and that
/// page; or no stack, and the popover is its own page.
async fn model_stack<T: MenuTree>(
    tree: &T,
    popover: &NodeRef,
    only: &NodeRef,
    scope: &mut Scope,
) -> Result<(Option<NodeRef>, NodeRef), CallError> {
    if scope.owns(only) && tree.role(only).await? == role::PANEL {
        if let [visible] = tree.children(only).await?.as_slice() {
            if scope.owns(visible) {
                scope.admit(vec![only.clone(), visible.clone()]);
                return Ok((Some(only.clone()), visible.clone()));
            }
        }
    }
    Ok((None, popover.clone()))
}

async fn menu<T: MenuTree>(
    tree: &T,
    popover: &NodeRef,
    owner: &NodeRef,
    items: Vec<Gtk3Item>,
    stack: Option<NodeRef>,
    page: NodeRef,
) -> Result<Gtk3Menu, CallError> {
    let (title, title_from_name, mnemonic) = popover_title(tree, popover, owner).await?;
    Ok(Gtk3Menu {
        title,
        title_from_name,
        mnemonic,
        origin: MenuOrigin::Popover {
            owner: owner.clone(),
            popover: popover.clone(),
            stack,
            page,
        },
        items,
    })
}

/// Owner's description (tooltip), else its name, else the popover's name;
/// the mnemonic from the owner's key binding. The tooltip comes first: GTK
/// names a menu button with no label or accessible name "Menu"
/// (translated), so its name says nothing (G1-12). Also whether the title
/// is the owner's name (`Gtk3Menu::title_from_name`).
async fn popover_title<T: MenuTree>(
    tree: &T,
    popover: &NodeRef,
    owner: &NodeRef,
) -> Result<(String, bool, Option<char>), CallError> {
    let mut title = soft(tree.description(owner).await)?;
    let mut from_name = false;
    if title.trim().is_empty() {
        title = soft(tree.name(owner).await)?;
        from_name = !title.trim().is_empty();
    }
    if title.trim().is_empty() {
        title = soft(tree.name(popover).await)?;
    }
    let mnemonic = key_mnemonic(tree, owner).await?;
    Ok((title.trim().to_string(), from_name, mnemonic))
}

pub(super) async fn key_mnemonic<T: MenuTree>(
    tree: &T,
    node: &NodeRef,
) -> Result<Option<char>, CallError> {
    let list = soft(tree.action_entries(node).await)?;
    Ok(super::page::pick_click(&list).and_then(|i| parse_key_binding(&list[i].key_binding).0))
}

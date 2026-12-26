//! Reading menu items: a popover page (GtkPopoverMenu's visible stack
//! child, or a plain popover's content) and a GtkMenu's children.

use super::scope::{fatal, Scope};
use super::types::{enabled_bits, parse_key_binding, role, state, Gtk3Item, ItemKind};
use super::MenuTree;
use crate::atspi::{CallError, NodeRef};

/// Nesting allowed inside one popover page or GtkMenu.
const MAX_NESTING: usize = 12;

/// What a popover page turned out to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    /// Only menu-like nodes: these items.
    Menu(Vec<Gtk3Item>),
    /// A submenu page is showing (its first node is GTK's back button):
    /// the popover was navigated. `items` excludes the back button.
    OnSubmenu { back: NodeRef, items: Vec<Gtk3Item> },
    /// Holds something that is not a menu item (entry, list, unnamed
    /// button...) or no button at all: a widget popover, ignored.
    NotMenu,
}

enum Raw {
    Button(NodeRef, u32),
    Separator(NodeRef),
    Heading(NodeRef, String),
}

fn is_button(r: u32) -> bool {
    matches!(
        r,
        role::PUSH_BUTTON | role::CHECK_BOX | role::RADIO_BUTTON | role::TOGGLE_BUTTON
    )
}

/// Reads one popover page. `paged`: the page is a GtkStack child, so a
/// leading button directly under it is a submenu page's back button.
/// Children another application owns, or already seen, are left out.
pub(crate) async fn read_page<T: MenuTree>(
    tree: &T,
    page: &NodeRef,
    paged: bool,
    scope: &mut Scope,
) -> Result<Page, CallError> {
    let mut raw = Vec::new();
    // Depth-first, in order: (node, depth below the page).
    let mut stack: Vec<(NodeRef, usize)> = scope
        .admit(tree.children(page).await?)
        .into_iter()
        .rev()
        .map(|n| (n, 1))
        .collect();
    let mut first_direct: Option<(NodeRef, u32)> = None;
    while let Some((node, depth)) = stack.pop() {
        let r = tree.role(&node).await?;
        if depth == 1 && first_direct.is_none() {
            first_direct = Some((node.clone(), r));
        }
        match r {
            role::FILLER | role::PANEL if depth < MAX_NESTING => {
                let kids = scope.admit(tree.children(&node).await?);
                stack.extend(kids.into_iter().rev().map(|k| (k, depth + 1)));
            }
            role::SEPARATOR => raw.push(Raw::Separator(node)),
            role::LABEL => {
                let name = tree.name(&node).await?;
                if !name.trim().is_empty() {
                    raw.push(Raw::Heading(node, name));
                }
            }
            r if is_button(r) => raw.push(Raw::Button(node, r)),
            _ => return Ok(Page::NotMenu),
        }
    }
    let mut back = None;
    if let Some((node, r)) = first_direct {
        if paged && is_button(r) {
            back = Some(node);
        }
    }
    let mut items = Vec::new();
    for entry in raw {
        match entry {
            Raw::Button(node, _) if Some(&node) == back.as_ref() => {}
            Raw::Button(node, r) => {
                let item = read_item(tree, &node, r).await?;
                if item.label.trim().is_empty() {
                    return Ok(Page::NotMenu);
                }
                items.push(item);
            }
            Raw::Separator(node) => items.push(marker(node, ItemKind::Separator, String::new())),
            Raw::Heading(node, name) => items.push(marker(node, ItemKind::Heading, name)),
        }
    }
    if !items.iter().any(Gtk3Item::clickable) {
        return Ok(Page::NotMenu);
    }
    let items = tidy(items);
    Ok(match back {
        Some(back) => Page::OnSubmenu { back, items },
        None => Page::Menu(items),
    })
}

/// A GtkMenu's items, submenus included (MENU children are submenus).
/// Children another application owns, or already seen, are left out.
pub(crate) async fn read_gtk_menu<T: MenuTree>(
    tree: &T,
    menu: &NodeRef,
    nesting: usize,
    scope: &mut Scope,
) -> Result<Vec<Gtk3Item>, CallError> {
    let mut items = Vec::new();
    for kid in scope.admit(tree.children(menu).await?) {
        let r = match tree.role(&kid).await {
            Ok(r) => r,
            Err(e) if fatal(&e) => return Err(e),
            Err(_) => continue,
        };
        let item = match r {
            role::MENU_ITEM | role::CHECK_MENU_ITEM | role::RADIO_MENU_ITEM => {
                read_item(tree, &kid, r).await?
            }
            role::MENU if nesting < MAX_NESTING => {
                let mut item = read_item(tree, &kid, r).await?;
                item.kind = ItemKind::Submenu(
                    Box::pin(read_gtk_menu(tree, &kid, nesting + 1, scope)).await?,
                );
                item
            }
            role::SEPARATOR => marker(kid, ItemKind::Separator, String::new()),
            // Tearoff items and anything unexpected are not menu entries.
            _ => continue,
        };
        items.push(item);
    }
    Ok(tidy(items))
}

/// Name, state and key binding of one item node.
pub(crate) async fn read_item<T: MenuTree>(
    tree: &T,
    node: &NodeRef,
    r: u32,
) -> Result<Gtk3Item, CallError> {
    let label = tree.name(node).await?;
    let bits = tree.state(node).await?;
    // A disabled GtkMenuItem lists no actions; no interface is not an error.
    let binding = match tree.action_entries(node).await {
        Ok(list) => pick_click(&list).map(|i| list[i].key_binding.clone()),
        Err(e) if fatal(&e) => return Err(e),
        Err(_) => None,
    };
    let (mnemonic, accel) = binding
        .as_deref()
        .map(parse_key_binding)
        .unwrap_or_default();
    let checked = bits & state::CHECKED != 0;
    let kind = match r {
        role::CHECK_MENU_ITEM | role::TOGGLE_BUTTON => ItemKind::Check {
            checked: Some(checked),
        },
        role::RADIO_MENU_ITEM => ItemKind::Radio {
            checked: Some(checked),
        },
        // GtkModelButton never sets CHECKED on its accessible.
        role::CHECK_BOX => ItemKind::Check { checked: None },
        role::RADIO_BUTTON => ItemKind::Radio { checked: None },
        _ => ItemKind::Action,
    };
    Ok(Gtk3Item {
        label,
        mnemonic,
        accel,
        enabled: enabled_bits(bits),
        kind,
        node: node.clone(),
    })
}

/// The index of the action that clicks: "click", else "activate", by name
/// (case-insensitive: GTK3 says "Click"), never by position.
pub(crate) fn pick_click(list: &[super::ActionEntry]) -> Option<usize> {
    ["click", "activate"]
        .iter()
        .find_map(|want| list.iter().position(|a| a.name.eq_ignore_ascii_case(want)))
}

fn marker(node: NodeRef, kind: ItemKind, label: String) -> Gtk3Item {
    Gtk3Item {
        label,
        mnemonic: None,
        accel: None,
        enabled: false,
        kind,
        node,
    }
}

/// No leading, trailing or doubled separators, and none right after a
/// heading (GTK3 draws a section label between two separators).
pub(crate) fn tidy(items: Vec<Gtk3Item>) -> Vec<Gtk3Item> {
    let mut out: Vec<Gtk3Item> = Vec::with_capacity(items.len());
    for item in items {
        if item.kind == ItemKind::Separator {
            match out.last().map(|l| &l.kind) {
                None | Some(ItemKind::Separator) | Some(ItemKind::Heading) => continue,
                _ => {}
            }
        }
        out.push(item);
    }
    while out.last().is_some_and(|l| l.kind == ItemKind::Separator) {
        out.pop();
    }
    out
}

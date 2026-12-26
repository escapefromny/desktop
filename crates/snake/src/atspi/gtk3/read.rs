//! One bounded walk under a GTK3 frame that finds its prebuilt menus
//! (what counts as a menu: see `mod.rs`). Subtrees that cannot hold a menu
//! (tables, trees, lists, text, terminals, documents) are not entered, nor
//! are combo boxes: their GtkMenu holds a form value's choices, and
//! clicking one changes the value (G1-1). The
//! walk, menu contents included, visits each node once and stays on the
//! frame's application (`scope.rs`). It records the chain to every node
//! it reads, and reads a menu button's menu only in a bar (`bars.rs`,
//! G1-11): popovers, which are the frame's children, wait until the walk
//! has reached their owners.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::bars::Layout;
use super::page::read_gtk_menu;
use super::popover::{key_mnemonic, owned_popover, popover_owner, PopupFor};
use super::scope::{fatal, soft, Scope};
use super::types::{role, Gtk3Menu, MenuOrigin};
use super::MenuTree;
use crate::atspi::{CallError, Limits, NodeRef};

/// What a read cost and skipped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadStats {
    pub elapsed: Duration,
    /// Nodes whose role was read during the search (menu contents not
    /// counted).
    pub visited: usize,
    /// Popovers that are widgets, not menus.
    pub popovers_ignored: usize,
    /// Popovers that pop up for something other than a menu button the
    /// walk reached (a confirmation on a plain button, a context menu on a
    /// list, a widget of another application or frame, an owner whose
    /// role could not be read): never entered, read or clicked (G1-8).
    pub popovers_unowned: usize,
    /// Popovers of menu buttons outside a header bar, title bar or
    /// toolbar (a list row's, content's): never entered, read or clicked
    /// (G1-11, `bars.rs`).
    pub popovers_outside_bars: usize,
    /// Toggle buttons (menu buttons or not) outside a header bar, title
    /// bar or toolbar: their GtkMenus are never read, and they are not
    /// entered (G1-11).
    pub buttons_outside_bars: usize,
    /// Hand-built GtkPopoverMenus whose pages do not link up to their
    /// openers (`pages.rs`): skipped.
    pub popovers_unlinked: usize,
    /// Popovers left on a submenu page (navigated by someone): skipped.
    pub popovers_navigated: usize,
    /// MENU or POPUP_MENU nodes outside a menu bar: skipped. GTK 3.24 has
    /// none but a combo box's, which is not entered; a menu button's
    /// GtkMenu lists its items directly under the button.
    pub menus_unowned: usize,
    /// Menus that failed to read (a node vanished mid-read): skipped.
    pub menus_failed: usize,
    /// A limit stopped the search early.
    pub truncated: bool,
}

fn pruned(r: u32) -> bool {
    matches!(
        r,
        role::TABLE
            | role::TREE
            | role::TREE_TABLE
            | role::LIST
            | role::TEXT
            | role::TERMINAL
            | role::DOCUMENT_FRAME
            | role::COMBO_BOX
    )
}

/// What a GtkMenu lists: items, separators, and a submenu's item (MENU).
fn menu_child(r: u32) -> bool {
    matches!(
        r,
        role::MENU_ITEM
            | role::CHECK_MENU_ITEM
            | role::RADIO_MENU_ITEM
            | role::MENU
            | role::SEPARATOR
            | role::TEAROFF_MENU_ITEM
    )
}

/// Finds every menu under `frame`. An error on the frame, a dead bus or an
/// app that stopped answering fails the read; any other error inside one
/// menu skips that menu.
pub(crate) async fn read_menus<T: MenuTree>(
    tree: &T,
    frame: &NodeRef,
    limits: Limits,
) -> Result<(Vec<Gtk3Menu>, ReadStats), CallError> {
    let started = Instant::now();
    let mut stats = ReadStats::default();
    let mut menus = Vec::new();
    let mut scope = Scope::new(frame);
    let mut layout = Layout::new(limits.max_depth);
    // Popovers wait for the walk to reach their owners: (where in `menus`
    // they go, popover, owner).
    let mut popovers: Vec<(usize, NodeRef, NodeRef)> = Vec::new();
    // (node, depth, parent; None for the frame's children)
    let mut queue: VecDeque<(NodeRef, usize, Option<NodeRef>)> = scope
        .admit(tree.children(frame).await?)
        .into_iter()
        .map(|k| (k, 1, None))
        .collect();
    stats.visited = 1;
    while let Some((node, depth, parent)) = queue.pop_front() {
        if stats.visited >= limits.max_nodes {
            stats.truncated = true;
            break;
        }
        stats.visited += 1;
        let r = match tree.role(&node).await {
            Ok(r) => r,
            Err(e) if fatal(&e) => return Err(e),
            Err(_) => {
                if depth == 1 {
                    layout.frame_kid_unknown();
                }
                continue;
            }
        };
        layout.reach(&node, r, parent.as_ref());
        if depth == 1 && !matches!(r, role::MENU_BAR | role::PANEL) {
            layout.frame_kid(&node);
        }
        // Some(menus): a menu node (or popover), read and not entered.
        let found = match r {
            role::MENU_BAR => menu_bar(tree, &node, &mut scope).await.map(Some),
            // A menu button, or any other toggle button, outside a header
            // bar, title bar or toolbar: never read or entered (G1-11).
            role::TOGGLE_BUTTON if !layout.in_bar(&node) => {
                stats.buttons_outside_bars += 1;
                continue;
            }
            // A menu button's GtkMenu, or None (any other toggle button).
            role::TOGGLE_BUTTON => button_menu(tree, &node, &mut scope)
                .await
                .map(|m| m.map(|m| vec![m])),
            // A MENU elsewhere (a combo box's, or a widget's of any other
            // kind) is not the app's menu, and is neither read nor entered.
            role::MENU | role::POPUP_MENU => {
                stats.menus_unowned += 1;
                continue;
            }
            role::PANEL if depth == 1 => match popover_owner(tree, &node, &scope).await {
                // Read once the walk has placed its owner (below).
                Ok(PopupFor::Owner(owner)) => {
                    popovers.push((menus.len(), node, owner));
                    continue;
                }
                Ok(PopupFor::Foreign) => {
                    stats.popovers_unowned += 1;
                    continue;
                }
                Ok(PopupFor::Nothing) => {
                    layout.frame_kid(&node);
                    Ok(None)
                }
                Err(e) => {
                    layout.frame_kid_unknown();
                    Err(e)
                }
            },
            _ => Ok(None),
        };
        match found {
            Ok(Some(found)) => {
                menus.extend(found);
                continue;
            }
            Ok(None) => {}
            Err(e) if fatal(&e) => return Err(e),
            Err(e) => {
                println!("[gtk3] skipped a menu at {node}: {e}");
                stats.menus_failed += 1;
                continue;
            }
        }
        if pruned(r) {
            continue;
        }
        if depth >= limits.max_depth {
            stats.truncated = true;
            continue;
        }
        match tree.children(&node).await {
            Ok(kids) => queue.extend(
                scope
                    .admit(kids)
                    .into_iter()
                    .map(|k| (k, depth + 1, Some(node.clone()))),
            ),
            Err(e) if fatal(&e) => return Err(e),
            Err(_) => {}
        }
    }
    // Last first, so the earlier positions still hold.
    for (at, pop, owner) in popovers.into_iter().rev() {
        let found = match owned_popover(tree, &pop, &owner, &layout, &mut scope, &mut stats).await {
            Ok(m) => m,
            Err(e) if fatal(&e) => return Err(e),
            Err(e) => {
                println!("[gtk3] skipped a menu at {pop}: {e}");
                stats.menus_failed += 1;
                None
            }
        };
        menus.splice(at..at, found);
    }
    stats.elapsed = started.elapsed();
    Ok((menus, stats))
}

/// Each MENU child of a menu bar is one top-level menu.
async fn menu_bar<T: MenuTree>(
    tree: &T,
    bar: &NodeRef,
    scope: &mut Scope,
) -> Result<Vec<Gtk3Menu>, CallError> {
    let mut out = Vec::new();
    for kid in scope.admit(tree.children(bar).await?) {
        if tree.role(&kid).await? != role::MENU {
            continue;
        }
        out.push(Gtk3Menu {
            title: tree.name(&kid).await?,
            title_from_name: false,
            mnemonic: key_mnemonic(tree, &kid).await?,
            origin: MenuOrigin::MenuBar {
                bar: bar.clone(),
                menu: kid.clone(),
            },
            items: read_gtk_menu(tree, &kid, 0, scope).await?,
        });
    }
    Ok(out)
}

/// A GtkMenuButton whose menu is a GtkMenu (`use_popover` off, or a
/// `popup`; a GtkMenuToolButton's arrow too). GTK 3.24 lists that menu's
/// items directly under the button (dumped headlessly), with no MENU node
/// between, so the button is the menu when it has children and all are
/// menu items or separators, at least one an item. Else None: a plain
/// toggle button (its label or image), which the walk enters as before.
/// Title: the button's description (tooltip), else its name (GTK names an
/// unnamed menu button "Menu", so the name is never empty; G1-12).
async fn button_menu<T: MenuTree>(
    tree: &T,
    button: &NodeRef,
    scope: &mut Scope,
) -> Result<Option<Gtk3Menu>, CallError> {
    // Peek without marking them seen: `read_gtk_menu` admits them.
    let kids = tree.children(button).await?;
    if kids.is_empty() || !kids.iter().all(|k| scope.owns(k)) {
        return Ok(None);
    }
    let mut items = 0;
    for kid in &kids {
        let r = tree.role(kid).await?;
        if !menu_child(r) {
            return Ok(None);
        }
        if !matches!(r, role::SEPARATOR | role::TEAROFF_MENU_ITEM) {
            items += 1;
        }
    }
    if items == 0 {
        return Ok(None);
    }
    let mut title = soft(tree.description(button).await)?;
    let title_from_name = title.trim().is_empty();
    if title_from_name {
        title = soft(tree.name(button).await)?;
    }
    Ok(Some(Gtk3Menu {
        title: title.trim().to_string(),
        title_from_name,
        mnemonic: key_mnemonic(tree, button).await?,
        origin: MenuOrigin::Menu {
            owner: button.clone(),
            menu: button.clone(),
        },
        items: read_gtk_menu(tree, button, 0, scope).await?,
    }))
}

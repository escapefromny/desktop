//! G1's per-window cache entry and the menu-open state refresh. The map of
//! windows, its per-window slots and the pid cache are A1's (`cache.rs`):
//! no lock is held across a call into an app except the window's own slot.

use super::types::{enabled_bits, state, Gtk3Item, Gtk3Menu, ItemKind};
use super::MenuTree;
use crate::atspi::{CallError, NodeRef};

/// One window's menus as last read.
pub(crate) struct Entry {
    /// The tree generation (a11y bus connection) the refs belong to.
    pub generation: u64,
    /// False when the frame was taken although its Name is not the
    /// window's title (A1-3): used for the call that read it, never reused.
    pub exact: bool,
    pub menus: Vec<Gtk3Menu>,
}

impl Entry {
    /// Whether the entry can be reused under `generation`.
    pub fn valid(&self, generation: u64) -> bool {
        self.generation == generation && self.exact
    }
}

pub(super) fn find<'a>(items: &'a [Gtk3Item], path: &str) -> Option<&'a Gtk3Item> {
    super::types::flatten(items)
        .into_iter()
        .find(|i| i.node.path == path)
}

pub(super) fn find_mut<'a>(items: &'a mut [Gtk3Item], path: &str) -> Option<&'a mut Gtk3Item> {
    for it in items.iter_mut() {
        if it.node.path == path {
            return Some(it);
        }
        if let ItemKind::Submenu(kids) = &mut it.kind {
            if let Some(found) = find_mut(kids, path) {
                return Some(found);
            }
        }
    }
    None
}

/// Re-reads the state of every item that has one (separators and headings
/// do not), recursing into submenus. An error comes with the node it
/// failed on.
pub(super) async fn refresh<T: MenuTree>(
    tree: &T,
    items: &mut [Gtk3Item],
    count: &mut usize,
) -> Result<(), (CallError, NodeRef)> {
    for item in items.iter_mut() {
        if matches!(item.kind, ItemKind::Separator | ItemKind::Heading) {
            continue;
        }
        let bits = match tree.state(&item.node).await {
            Ok(bits) => bits,
            Err(e) => return Err((e, item.node.clone())),
        };
        *count += 1;
        if bits & state::DEFUNCT != 0 {
            let e = CallError::Gone(format!("{} is defunct", item.node));
            return Err((e, item.node.clone()));
        }
        item.enabled = enabled_bits(bits);
        let checked = bits & state::CHECKED != 0;
        match &mut item.kind {
            ItemKind::Check { checked: Some(c) } | ItemKind::Radio { checked: Some(c) } => {
                *c = checked
            }
            ItemKind::Submenu(kids) => Box::pin(refresh(tree, kids, count)).await?,
            _ => {}
        }
    }
    Ok(())
}

/// Turns the opener whose submenu holds `node` back into a plain item, so
/// that a submenu holding a stale node is not carried into a fresh read
/// (G1-6).
pub(super) fn unlearn_holding(items: &mut [Gtk3Item], node: &NodeRef) {
    for it in items.iter_mut() {
        if let ItemKind::Submenu(kids) = &mut it.kind {
            if kids.iter().any(|k| k.node == *node) {
                it.kind = ItemKind::Action;
            } else {
                unlearn_holding(kids, node);
            }
        }
    }
}

/// Puts popover submenus learned by clicking their opener (`submenu.rs`)
/// back into a fresh read, where the opener is read as a plain item again.
/// The opener is found by its node, wherever it is now: a node is unique
/// in the app (its path), and the submenu is that opener's, so the menu
/// it sits in adds nothing (G1-4, M9). Only a plain item takes one: a
/// GtkMenu's own submenus are read as submenus again anyway. Returns how
/// many were carried.
pub(super) fn carry_learned(old: &[Gtk3Menu], new: &mut [Gtk3Menu]) -> usize {
    let mut carried = 0;
    for was in old {
        for item in super::types::flatten(&was.items) {
            if !matches!(item.kind, ItemKind::Submenu(_)) {
                continue;
            }
            let now = new
                .iter_mut()
                .find_map(|m| find_mut(&mut m.items, &item.node.path));
            if let Some(it) = now.filter(|it| it.kind == ItemKind::Action) {
                it.kind = item.kind.clone();
                carried += 1;
            }
        }
    }
    carried
}

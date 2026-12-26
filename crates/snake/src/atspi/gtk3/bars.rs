//! Where a menu button sits (G1-11, Brandon's ruling): outside real menu
//! bars, a menu button's menu (popover or GtkMenu) is read only when the
//! button sits in a header bar, a title bar or a toolbar. A menu button
//! anywhere else (a list row, a sidebar, content, a stack of content) acts
//! on that content, so it is never read, entered or clicked.
//!
//! The ancestor chain is the one the walk itself took from the frame down
//! to the button: every link a child the walk read (its role) on this
//! application, at most `max_depth` deep. A button the walk did not reach
//! (an ancestor whose role could not be read, a pruned subtree, deeper
//! than `max_depth`, another frame or another application) has no chain
//! and fails closed. GetParent is not used: GTK's Parent links skip and
//! add nodes the children lists do not show (dumped headlessly: an action
//! bar's buttons name a parent that is not in the tree, a popover names
//! its button).
//!
//! What counts as a bar, from GTK 3.24's roles (dumped headlessly):
//! - a TOOL_BAR (GtkToolbar; its GtkToolItems are PANELs under it);
//! - a TITLE_BAR (HdyTitleBar);
//! - the window's title bar: GTK lists a frame's children as [title bar,
//!   content, popovers..., menu bar], so when the frame has exactly two
//!   children that are not popovers or menu bars, the first is the title
//!   bar (a GtkHeaderBar or HdyHeaderBar set as titlebar, GTK's default
//!   CSD bar, a custom one). One child is the content alone (no title
//!   bar); any other count, or a frame child whose kind could not be
//!   read, means no title bar.
//!
//! GtkHeaderBar and HdyHeaderBar are PANELs, like GtkFrame, GtkGrid, a
//! GtkStack page and GtkActionBar, so a header bar placed inside the
//! content (a HdyWindow's) cannot be told from content and is not read.
//! GtkActionBar does not count as a toolbar: it cannot be told apart by
//! role, and its buttons usually act on the view's content or selection.
//! A chain through a list box or a list row (LIST_BOX, LIST_ITEM,
//! TABLE_CELL) is refused even under a bar: such a button acts on its
//! row. So is a chain through a notebook (PAGE_TAB_LIST > PAGE_TAB): a
//! notebook page is content, even one placed inside a custom title bar.

use std::collections::HashMap;

use super::types::role;
use crate::atspi::NodeRef;

pub(super) struct Layout {
    /// Every node whose role the walk read: (role, parent); parent None
    /// for a child of the frame.
    reached: HashMap<NodeRef, (u32, Option<NodeRef>)>,
    /// The frame's children that are not popovers or menu bars, in order.
    frame_kids: Vec<NodeRef>,
    /// A frame child whose kind could not be read.
    frame_unknown: bool,
    max_depth: usize,
}

impl Layout {
    pub fn new(max_depth: usize) -> Self {
        Layout {
            reached: HashMap::new(),
            frame_kids: Vec::new(),
            frame_unknown: false,
            max_depth,
        }
    }

    /// The walk read `node`'s role; `parent` None for a frame child.
    pub fn reach(&mut self, node: &NodeRef, r: u32, parent: Option<&NodeRef>) {
        self.reached
            .entry(node.clone())
            .or_insert((r, parent.cloned()));
    }

    /// A frame child that is neither a popover nor a menu bar.
    pub fn frame_kid(&mut self, node: &NodeRef) {
        self.frame_kids.push(node.clone());
    }

    /// A frame child whose role or relations could not be read.
    pub fn frame_kid_unknown(&mut self) {
        self.frame_unknown = true;
    }

    /// The role the walk read for `node`, if it reached it.
    pub fn role_of(&self, node: &NodeRef) -> Option<u32> {
        self.reached.get(node).map(|(r, _)| *r)
    }

    fn titlebar(&self) -> Option<&NodeRef> {
        match self.frame_kids.as_slice() {
            [bar, _content] if !self.frame_unknown => Some(bar),
            _ => None,
        }
    }

    /// Whether `button` sits in a header bar, title bar or toolbar. Valid
    /// once the walk has read every child of the frame (it is breadth
    /// first, so for any node deeper than them).
    pub fn in_bar(&self, button: &NodeRef) -> bool {
        let Some((_, mut parent)) = self.reached.get(button).cloned() else {
            return false;
        };
        let titlebar = self.titlebar();
        let mut bar = false;
        for _ in 0..self.max_depth {
            let Some(node) = parent else {
                // Reached the frame.
                return bar;
            };
            // Defensive: a reached node's parent was reached before it.
            let Some((r, up)) = self.reached.get(&node).cloned() else {
                return false;
            };
            if matches!(
                r,
                role::LIST_BOX
                    | role::LIST_ITEM
                    | role::TABLE_CELL
                    | role::PAGE_TAB_LIST
                    | role::PAGE_TAB
            ) {
                return false;
            }
            if matches!(r, role::TOOL_BAR | role::TITLE_BAR) || titlebar == Some(&node) {
                bar = true;
            }
            parent = up;
        }
        // Defensive: a reached node is at most `max_depth` deep, so its
        // chain reaches the frame within the loop.
        false
    }
}

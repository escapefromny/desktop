//! `MenuTree` with A1's per-call deadlines (`Timeouts::read`) and the
//! operation's budget, if any, on G1's own reads; `Tree`'s calls get
//! theirs from A1's `Deadline`.

use super::{ActionEntry, MenuTree};
use crate::atspi::deadline::Deadline;
use crate::atspi::{CallError, NodeRef};

impl<T: MenuTree> MenuTree for Deadline<'_, T> {
    async fn relations(&self, node: &NodeRef) -> Result<Vec<(u32, Vec<NodeRef>)>, CallError> {
        self.within(
            self.limits.read,
            "GetRelationSet",
            node,
            self.tree.relations(node),
        )
        .await
    }

    async fn description(&self, node: &NodeRef) -> Result<String, CallError> {
        self.within(
            self.limits.read,
            "Description",
            node,
            self.tree.description(node),
        )
        .await
    }

    async fn action_entries(&self, node: &NodeRef) -> Result<Vec<ActionEntry>, CallError> {
        self.within(
            self.limits.read,
            "GetActions",
            node,
            self.tree.action_entries(node),
        )
        .await
    }
}

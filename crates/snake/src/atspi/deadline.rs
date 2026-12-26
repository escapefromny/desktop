//! Per-call deadlines on the calls snake makes into an app (design.md
//! S1-2): a read that takes longer than `Timeouts::read` (250 ms) means the
//! source is missing for this menu, and the item falls back to its next
//! source. A timeout is that app's failure only (`CallError::Timeout`): the
//! connection is not dropped and the bus generation is not bumped.
//!
//! A whole operation has a budget too (review A1-12): an app that answers
//! every call just inside the per-call deadline would otherwise hold a
//! menu (and the window's slot) for seconds, call after call. A `Deadline`
//! made with `Budget` cuts each call at whichever comes first, its own
//! deadline or the end of the operation's budget, and the operation then
//! fails with `CallError::Timeout` like a single slow call.
//!
//! The timers are async-io's, not tokio's: they run on any executor
//! (review A1-17). `within` is S1's own (`crate::app_call::within`), so
//! A1/G1 and S1 bound their calls into apps the same way.

use std::future::Future;
use std::time::{Duration, Instant};

use super::tree::{CallError, NodeRef, Tree};

pub(crate) use crate::app_call::within;

/// Waits `d`, on any executor.
pub(crate) async fn sleep(d: Duration) {
    async_io::Timer::after(d).await;
}

/// How long one call into an app may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeouts {
    /// Every read (GetChildren, GetRole, Name, GetState, GetInterfaces,
    /// GetActions, GetConnectionUnixProcessID): 250 ms, the menu-open
    /// budget of design.md S1-2. P0.6 measured each under 5 ms.
    pub read: Duration,
    /// DoAction. GTK runs the action inside the call before it answers, so
    /// an action that does real work (save, print setup) may take longer
    /// than a read: 1.5 s. A DoAction that times out may still have run
    /// and is never retried.
    pub action: Duration,
    /// How long `activate` waits for the window to have the keyboard
    /// before running a widget-scoped action: GTK ignores those while the
    /// window is inactive, though DoAction answers true (`focus.rs`). The
    /// caller activates right after snake's menu closed, while the shell
    /// hands the keyboard back: 500 ms.
    pub active_wait: Duration,
    /// After the window was last seen inactive, how long `activate` waits
    /// once it is active again before a widget-scoped DoAction: GTK
    /// sometimes drops a select-all made right after the keyboard came
    /// back (`focus.rs`). 100 ms.
    pub settle: Duration,
    /// How long `focus_in` waits for a window it saw inactive, or with
    /// nothing focused, to become active before it captures the focus
    /// (review A1-10): the shell's focus change can reach snake before
    /// the keyboard reaches GTK. Picking a window in the overview hands
    /// the keyboard over only once the overview has closed, about 0.5 s
    /// after the key under the headless shell: 1 s.
    pub focus_wait: Duration,
    /// The menu-open read as a whole (A1's `actions` re-read: the focus
    /// check and one GetActions per kept node; G1's state refresh): the
    /// 250 ms budget of design.md S1-2, for the menu, not per call.
    pub menu_read: Duration,
    /// Mapping and walking (or reading the menus of) a window as a whole,
    /// and the lookup before a DoAction: 1 s. P0.6: Text Editor's walk
    /// takes about 150 ms.
    pub walk: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Timeouts {
            read: Duration::from_millis(250),
            action: Duration::from_millis(1500),
            active_wait: Duration::from_millis(500),
            settle: Duration::from_millis(100),
            focus_wait: Duration::from_secs(1),
            menu_read: Duration::from_millis(250),
            walk: Duration::from_secs(1),
        }
    }
}

/// `tree` with `limits` applied to every call, and with `budget` (if any)
/// to all of them together.
pub(crate) struct Deadline<'a, T> {
    pub tree: &'a T,
    pub limits: Timeouts,
    pub budget: Option<Budget>,
}

/// The end of one operation's budget.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Budget {
    pub end: Instant,
    pub total: Duration,
    /// The operation, for the error ("menu-open read", "walk").
    pub what: &'static str,
}

impl Budget {
    /// A budget of `total` for `what`, starting now.
    pub fn starting_now(total: Duration, what: &'static str) -> Budget {
        Budget {
            end: Instant::now() + total,
            total,
            what,
        }
    }
}

impl<T> Deadline<'_, T> {
    /// Runs one call: cut at `limit`, or earlier at the end of the budget.
    pub(crate) async fn within<R>(
        &self,
        limit: Duration,
        what: &str,
        node: &NodeRef,
        fut: impl Future<Output = Result<R, CallError>>,
    ) -> Result<R, CallError> {
        let left = self
            .budget
            .map(|b| (b, b.end.saturating_duration_since(Instant::now())));
        let (wait, over) = match left {
            Some((b, left)) if left < limit => (left, Some(b)),
            _ => (limit, None),
        };
        match within(wait, fut).await {
            Some(r) => r,
            None => Err(CallError::Timeout(match over {
                Some(b) => format!(
                    "{what} on {node}: the {} took over {} ms",
                    b.what,
                    b.total.as_millis()
                ),
                None => format!("{what} on {node} took over {} ms", limit.as_millis()),
            })),
        }
    }
}

impl<T: Tree> Tree for Deadline<'_, T> {
    async fn children(&self, node: &NodeRef) -> Result<Vec<NodeRef>, CallError> {
        self.within(
            self.limits.read,
            "GetChildren",
            node,
            self.tree.children(node),
        )
        .await
    }

    async fn role(&self, node: &NodeRef) -> Result<u32, CallError> {
        self.within(self.limits.read, "GetRole", node, self.tree.role(node))
            .await
    }

    async fn name(&self, node: &NodeRef) -> Result<String, CallError> {
        self.within(self.limits.read, "Name", node, self.tree.name(node))
            .await
    }

    async fn state(&self, node: &NodeRef) -> Result<u64, CallError> {
        self.within(self.limits.read, "GetState", node, self.tree.state(node))
            .await
    }

    async fn interfaces(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        self.within(
            self.limits.read,
            "GetInterfaces",
            node,
            self.tree.interfaces(node),
        )
        .await
    }

    async fn actions(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        self.within(
            self.limits.read,
            "GetActions",
            node,
            self.tree.actions(node),
        )
        .await
    }

    async fn do_action(&self, node: &NodeRef, index: i32) -> Result<bool, CallError> {
        self.within(
            self.limits.action,
            "DoAction",
            node,
            self.tree.do_action(node, index),
        )
        .await
    }

    async fn pid_of(&self, bus_name: &str) -> Result<u32, CallError> {
        let node = NodeRef::new(bus_name, "");
        self.within(
            self.limits.read,
            "GetConnectionUnixProcessID",
            &node,
            self.tree.pid_of(bus_name),
        )
        .await
    }

    /// Not under a deadline: bounded by the tree's own connect timeout.
    async fn ready(&self) -> Result<(), CallError> {
        self.tree.ready().await
    }

    fn generation(&self) -> u64 {
        self.tree.generation()
    }
}

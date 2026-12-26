//! The handful of AT-SPI calls the client needs, as a trait, so the mapping,
//! walk, union and activation logic can be tested against an in-memory tree.
//! `ZbusTree` (in `bus.rs`) is the real one.

use std::fmt;

/// Registry root on the accessibility bus.
pub(crate) const REGISTRY: &str = "org.a11y.atspi.Registry";
pub(crate) const ROOT_PATH: &str = "/org/a11y/atspi/accessible/root";
/// AT-SPI role FRAME. GTK4 reports it for application windows, while
/// `GetRoleName` says "window" (P0.6), so match on the number.
pub(crate) const ROLE_FRAME: u32 = 23;
pub(crate) const IFACE_ACTION: &str = "org.a11y.atspi.Action";
/// AT-SPI state bits, as `Tree::state` packs `GetState`'s two words (word
/// 0 = bits 0..31). GTK4 sets ACTIVE on the frame while its window has the
/// keyboard, and FOCUSED on the focus widget only, only while its window
/// is active (`focus.rs`).
pub const STATE_ACTIVE: u64 = 1 << 1;
pub const STATE_FOCUSED: u64 = 1 << 12;

/// One accessible object: the bus name of its application and its path.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeRef {
    pub bus_name: String,
    pub path: String,
}

impl NodeRef {
    pub fn new(bus_name: impl Into<String>, path: impl Into<String>) -> Self {
        NodeRef {
            bus_name: bus_name.into(),
            path: path.into(),
        }
    }

    /// The registry's root, whose children are the applications.
    pub fn registry() -> Self {
        NodeRef::new(REGISTRY, ROOT_PATH)
    }
}

impl fmt::Display for NodeRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.bus_name, self.path)
    }
}

/// Why one call failed, sorted by what the caller should do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    /// The object or its application is gone (UnknownObject, ServiceUnknown,
    /// NameHasNoOwner). Cached refs to it are stale.
    Gone(String),
    /// The object exists but lacks the interface or method (UnknownMethod,
    /// UnknownInterface). GDBus also answers UnknownMethod for a path that
    /// no longer has any object, so for a node that had the interface before
    /// this means gone, too.
    NotSupported(String),
    /// The connection to the accessibility bus failed. The tree drops its
    /// connection and reconnects on the next call.
    Transport(String),
    /// The app did not answer in time (`Timeouts`; design.md S1-2). A
    /// failure of that app's call only: the connection is fine, nothing is
    /// reconnected and no cached ref is dropped.
    Timeout(String),
    /// Any other error reply.
    Other(String),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CallError::Gone(m) => write!(f, "object gone: {m}"),
            CallError::NotSupported(m) => write!(f, "not supported: {m}"),
            CallError::Transport(m) => write!(f, "accessibility bus: {m}"),
            CallError::Timeout(m) => write!(f, "no answer in time: {m}"),
            CallError::Other(m) => write!(f, "{m}"),
        }
    }
}

/// Sorts a D-Bus error name into a `CallError`.
pub(crate) fn classify_error_name(name: &str, message: String) -> CallError {
    let msg = format!("{name}: {message}");
    match name {
        "org.freedesktop.DBus.Error.UnknownObject"
        | "org.freedesktop.DBus.Error.ServiceUnknown"
        | "org.freedesktop.DBus.Error.NameHasNoOwner" => CallError::Gone(msg),
        "org.freedesktop.DBus.Error.UnknownMethod"
        | "org.freedesktop.DBus.Error.UnknownInterface"
        | "org.freedesktop.DBus.Error.UnknownProperty" => CallError::NotSupported(msg),
        // A reply that never came: that app's problem, not the bus's.
        "org.freedesktop.DBus.Error.NoReply" | "org.freedesktop.DBus.Error.Timeout" => {
            CallError::Timeout(msg)
        }
        "org.freedesktop.DBus.Error.Disconnected" => CallError::Transport(msg),
        _ => CallError::Other(msg),
    }
}

/// The AT-SPI calls the client makes. Only reads, plus `do_action`.
/// Nothing here can switch accessibility on (`org.a11y.Status` is never
/// written).
#[allow(async_fn_in_trait)]
pub trait Tree {
    /// `Accessible.GetChildren`.
    async fn children(&self, node: &NodeRef) -> Result<Vec<NodeRef>, CallError>;
    /// `Accessible.GetRole` (numeric).
    async fn role(&self, node: &NodeRef) -> Result<u32, CallError>;
    /// The `Accessible.Name` property.
    async fn name(&self, node: &NodeRef) -> Result<String, CallError>;
    /// `Accessible.GetState`, the two words packed into one (see
    /// `STATE_ACTIVE`, `STATE_FOCUSED`).
    async fn state(&self, node: &NodeRef) -> Result<u64, CallError>;
    /// `Accessible.GetInterfaces`.
    async fn interfaces(&self, node: &NodeRef) -> Result<Vec<String>, CallError>;
    /// `Action.GetActions`, names only, in index order.
    async fn actions(&self, node: &NodeRef) -> Result<Vec<String>, CallError>;
    /// `Action.DoAction(index)`.
    async fn do_action(&self, node: &NodeRef, index: i32) -> Result<bool, CallError>;
    /// `org.freedesktop.DBus.GetConnectionUnixProcessID` on the a11y bus.
    async fn pid_of(&self, bus_name: &str) -> Result<u32, CallError>;
    /// Connects if not connected, bounded by the tree's own connect
    /// timeout. The clients call this before an operation's deadlines
    /// start, so finding and connecting to the a11y bus (which may be
    /// launched on demand) is not charged to the first call's 250 ms read
    /// deadline (review A1-14). Nothing to do for an in-memory tree.
    async fn ready(&self) -> Result<(), CallError> {
        Ok(())
    }
    /// Bumped every time the tree connects to a (possibly new) a11y bus;
    /// refs cached under an older generation are dropped.
    fn generation(&self) -> u64;
}

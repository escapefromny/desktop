//! UI-facing state and effect types for [`super::Dock`].
use std::sync::Arc;

use gpui::{Bounds, Pixels};

use crate::art::page::Page;
use crate::protocol::{MenuEntry, ProgramMessage, Screen};

/// What the UI has open, as it tells the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    None,
    Menu,
    /// A stack's view; `closing` once its close has begun.
    View {
        closing: bool,
    },
}

/// A stack to open, with where.
#[derive(Clone, Debug)]
pub struct StackRequest {
    pub page: Arc<Page>,
    pub screen: Screen,
    /// The tile's centre on the monitor, raised as far as it has grown.
    pub tile: (f64, f64),
    /// The dock's strip of the monitor: x, y, width, height.
    pub strip: [f64; 4],
}

/// What the UI is to do.
#[derive(Clone, Debug)]
pub enum Effect {
    Say(ProgramMessage),
    /// Open the dock's window: everything to show it has come.
    Show,
    /// The window's size changed.
    Resize,
    /// Close whatever is open, at once.
    Dismiss,
    /// Close the open view, with its animation.
    CloseView,
    OpenMenu {
        key: String,
        entries: Vec<MenuEntry>,
        anchor: Bounds<Pixels>,
    },
    OpenStack(StackRequest),
    /// A tile left the dock with the pointer ([`super::Dock::carried`]).
    Lift,
    /// It was let go.
    Land,
    /// For the open view, if it is still showing the grid that asked.
    Subfolder(Arc<Page>),
    /// Exit with this status ([`crate::exit`]): `OK` when stdin ended,
    /// `FAILURE` when it could not be read.
    Quit(u8),
}

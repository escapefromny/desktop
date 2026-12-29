use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use tokio::sync::Mutex;
use zbus::{zvariant, Connection};

use crate::actions::ActionPaths;
use crate::atspi::WindowInfo;
use crate::chords::Chords;
use crate::daemon::a11y::A11y;
use crate::daemon::harvests::Harvests;
use crate::daemon::late::LateWaits;
use crate::daemon::late_reads::LateReads;
use crate::daemon::names::DisplayNames;
use crate::frame::Convention;
use crate::menu::Item;
use crate::offered::Offered;
use crate::resolve::harvested::Harvested;
use crate::resolve::Step;
use crate::window_menus::WindowMenus;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// One registered app menu (dbusmenu protocol).
#[derive(Debug, Clone)]
pub(crate) struct Registration {
    pub(crate) sender: String,
    pub(crate) menu_object_path: zvariant::OwnedObjectPath,
}

/// Tracks which protocol and connection the current focused app uses.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum MenuSource {
    GMenuModel {
        bus_name: String,
        menubar_path: String,
        app_actions_path: String,
        win_actions_path: String,
    },
    Dbusmenu {
        sender: String,
        object_path: zvariant::OwnedObjectPath,
    },
    #[default]
    None,
}

/// What the frame for the focused app is built from: kept on focus so each
/// OpenSubmenu("k:...") can rebuild it. The source is kept here too, so one
/// lock gives a consistent snapshot: a frame menu opened while focus is
/// changing is built entirely from the old app or entirely from the new.
#[derive(Debug, Clone, Default)]
pub(crate) struct FrameContext {
    /// Which focus change this context belongs to: ids snake offers are
    /// recorded for it, and ActivateItem checks them against it.
    pub(crate) generation: u64,
    /// The focus this context's AT-SPI reads belong to: its own
    /// generation, or for the extension's refetch served from the reads
    /// an update kept, that focus's (`daemon::late_reads`).
    pub(crate) origin: u64,
    /// The focused window's id, as FocusChanged gave it.
    pub(crate) window_id: u32,
    /// The exported source the frame reads, as chosen on focus.
    pub(crate) source: MenuSource,
    /// An exported source that matched the window but had no items on
    /// focus (G2): not read for the frame (`source` is None), only watched
    /// so that its fill refreshes the bar.
    pub(crate) empty_export: MenuSource,
    pub(crate) app_name: String,
    pub(crate) homepage: Option<String>,
    /// Which resolution step won (`crate::resolve`).
    pub(crate) step: Step,
    /// Whether the app is known to use the GTK keystroke convention
    /// (R2-2), decided with the step.
    pub(crate) convention: Convention,
    /// The curated menus (step 1), the GTK3 menus as read on focus (step
    /// 3), or the standard app menu (step 5).
    pub(crate) menus: Vec<Item>,
    /// The focused window's exported action groups, for `x:` items.
    pub(crate) actions: Option<ActionPaths>,
    /// The focused window, as AT-SPI maps it (`a:` and `n:` items).
    pub(crate) window: WindowInfo,
    /// Whether AT-SPI is used for this focus: the accessibility bus was
    /// running, and the window has a pid.
    pub(crate) a11y: bool,
    /// The harvest step 4 uses.
    pub(crate) harvest: Option<Arc<Harvested>>,
    /// The window's AT-SPI actions as read on focus, if they were.
    pub(crate) focus_actions: Option<BTreeSet<String>>,
}

/// Shared state for all interfaces.
#[derive(Debug, Clone)]
pub(crate) struct State {
    /// window-id → registration (dbusmenu protocol, keyed by XID)
    pub(crate) registrations: Arc<Mutex<HashMap<u32, Registration>>>,
    /// pid → (window id, registration), the last one last (for Wayland
    /// fallback matching)
    pub(crate) pid_registrations: Arc<Mutex<HashMap<u32, Vec<(u32, Registration)>>>>,
    /// The menus hauk told of, by the shell's number of the window.
    pub(crate) window_menus: Arc<WindowMenus>,
    pub(crate) conn: Connection,
    /// The connection that owns the daemon interface (for emitting signals)
    pub(crate) daemon_conn: Arc<Mutex<Option<Connection>>>,
    /// The focused app's context; its `source` is the menu source that
    /// OpenSubmenu and ActivateItem use.
    pub(crate) frame: Arc<Mutex<FrameContext>>,
    /// The last focus generation handed out; each FocusChanged takes the
    /// next.
    pub(crate) focus_seq: Arc<AtomicU64>,
    /// The latest FocusChanged started, (generation, window id), set with
    /// `focus_seq` under this lock: one newer than the installed focus is
    /// still in flight (M1b-7).
    pub(crate) focus_started: Arc<std::sync::Mutex<(u64, u32)>>,
    /// The (id, action) pairs offered for the current focus (S1-1).
    pub(crate) offered: Arc<std::sync::Mutex<Offered>>,
    /// The wait for a timed-out bar read's late reply (S1-10).
    pub(crate) late: Arc<std::sync::Mutex<LateWaits>>,
    /// A late focus-time AT-SPI read's result, for the refetch (M1b-3).
    pub(crate) late_reads: Arc<std::sync::Mutex<LateReads>>,
    /// Handle to cancel the current LayoutUpdated subscription
    pub(crate) layout_watch_cancel: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
    /// Key identifying what we're currently watching ("sender:path")
    pub(crate) layout_watch_key: Arc<Mutex<String>>,
    /// Tokio runtime handle (captured at startup for spawning from zbus context)
    pub(crate) tokio_handle: tokio::runtime::Handle,
    /// The AT-SPI clients (A1, G1).
    pub(crate) a11y: Arc<A11y>,
    /// GTK4 harvests (H1), run off the executor.
    pub(crate) harvests: Arc<Harvests>,
    /// cabbie's chords for the accelerators shown (C1).
    pub(crate) chords: Arc<Chords>,
    /// The `names.json` overrides, the `DisplayNames` property (B1-17).
    pub(crate) display_names: Arc<DisplayNames>,
}

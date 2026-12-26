//! Feeding the frame: the focused app's source menus, read fresh from its
//! exported menu or its GTK3 menus, built from its harvest and the layout
//! table, or taken from the curated or default menus kept on focus.

use std::collections::BTreeSet;

use crate::actions::avail::{uses_actions, Live};
use crate::actions::ActionTable;
use crate::app_call::APP_CALL_TIMEOUT;
use crate::dbusmenu::fetch_dbusmenu_toplevel;
use crate::frame::{self, Frame, FrameInput};
use crate::gmenu::{fetch_gmenu_tree, Marker};
use crate::menu::wire::Origin;
use crate::menu::Item;
use crate::model::MenuItem;
use crate::resolve::avail::{is_atspi, uses, Sources};
use crate::resolve::exported::{has_items, marked_menus};
use crate::resolve::{gtk3, layout_menus, Step};
use crate::state::{FrameContext, MenuSource};

use super::Daemon;

/// When the source is read.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Moment {
    /// On focus: dbusmenu submenus are primed; GMenuModel action states are
    /// not needed, only the menus' roles.
    Focus,
    /// When a frame menu opens: current enabled and toggle state.
    Open,
}

/// The window read through AT-SPI for one frame: on focus, what resolution
/// read; on a menu open, read again (`Daemon::open_reads`).
#[derive(Debug, Default)]
pub(super) struct Reads {
    /// The window's AT-SPI actions, None when not read or not readable.
    pub(super) atspi: Option<BTreeSet<String>>,
    /// The GTK3 menus as source menus, None when not read again.
    pub(super) gtk3: Option<Vec<Item>>,
}

impl Reads {
    pub(super) fn on_focus(ctx: &FrameContext) -> Self {
        Reads { atspi: ctx.focus_actions.clone(), gtk3: None }
    }
}

/// Menus with no marks: only an exported GMenuModel can carry them.
fn unmarked(menus: Vec<MenuItem>) -> Vec<(MenuItem, Marker)> {
    menus.into_iter().map(|m| (m, Marker::default())).collect()
}

impl Daemon {
    /// The source's top-level menus as the internal model, and whether an
    /// exported source matched but has no items (`resolve::exported`):
    /// resolution then goes on to step 3 (G2).
    ///
    /// An exported menu the app does not serve in time (any one call over
    /// APP_CALL_TIMEOUT, S1-9) is a missing source: no menus, so the frame
    /// is its baselines, and not "empty", so the extension does not retry
    /// into the busy app. On focus, snake keeps waiting for the late reply
    /// (S1-10, `late`): once the app answers, MenusChanged has the
    /// extension read the bar again, now with the app's menus.
    ///
    /// A GMenu source's action states (`DescribeAll`) are read on Open
    /// only, so the frame built on Focus has no boolean toggle states and
    /// F2's rule 4 does not see those toggles there (RB2-2,
    /// `frame::votes`).
    pub(super) async fn source_menus(&self, ctx: &FrameContext, moment: Moment) -> (Vec<Item>, bool) {
        let conn = &self.state.conn;
        let read = match &ctx.source {
            MenuSource::GMenuModel { bus_name, menubar_path, app_actions_path, win_actions_path } => fetch_gmenu_tree(
                conn,
                bus_name,
                menubar_path,
                app_actions_path,
                win_actions_path,
                moment == Moment::Open,
            )
            .await
            .map(|menus| (menus.unwrap_or_default(), Origin::GMenu)),
            MenuSource::Dbusmenu { sender, object_path } => {
                fetch_dbusmenu_toplevel(conn, sender, object_path.as_str(), moment == Moment::Focus)
                    .await
                    .map(|response| (unmarked(response.items), Origin::Dbusmenu))
            }
            MenuSource::None => return (ctx.menus.clone(), false),
        };
        let (menus, origin) = match read {
            Ok(read) => read,
            Err(late) => {
                println!("  [frame] the app's menu did not answer within {:?}: frame from the baselines", APP_CALL_TIMEOUT);
                // Only the bar's read waits: a frame menu opened meanwhile
                // does not change the bar.
                if moment == Moment::Focus {
                    self.wait_late(ctx, late);
                }
                return (vec![], false);
            }
        };
        // Menus or loose items (an old-style app menu) are both content.
        let wire: Vec<MenuItem> = menus.iter().map(|(m, _)| m.clone()).collect();
        let empty = !has_items(&wire, origin);
        if moment == Moment::Focus {
            if let Some(source) = menus.iter().find_map(|(_, marker)| marker.source.as_deref()) {
                println!("  [frame] the app's menubar is exported by {source:?}");
            }
        }
        (marked_menus(&menus, origin), empty)
    }

    /// What a menu open reads of the window through AT-SPI, by step: the
    /// GTK3 menus (step 3), or the action list when items run by AT-SPI
    /// actions (step 4, curated menus naming actions). Bounded (S1-2).
    pub(super) async fn open_reads(&self, ctx: &FrameContext) -> Reads {
        let a11y = &self.state.a11y;
        if !ctx.a11y {
            return Reads::default();
        }
        match ctx.step {
            Step::Gtk3 => Reads { atspi: None, gtk3: a11y.menus(&ctx.window).await.map(|m| gtk3::menus_of(&m, ctx.window.pid)) },
            Step::Harvest => Reads { atspi: a11y.actions(&ctx.window).await, gtk3: None },
            Step::Curated if uses(&ctx.menus, &is_atspi) => Reads { atspi: a11y.actions(&ctx.window).await, gtk3: None },
            _ => Reads::default(),
        }
    }

    /// Availability for opening the frame menu `submenu_id` of the frame
    /// built for `ctx` with `reads`: when any of its items can be run by an
    /// exported action, the window's actions are described now, once for
    /// the whole menu.
    pub(super) async fn availability(&self, ctx: &FrameContext, frame: &Frame, submenu_id: &str, reads: Reads) -> Sources {
        let wanted = frame.menu(submenu_id).is_some_and(|m| uses_actions(&m.items));
        let live = match &ctx.actions {
            Some(paths) if wanted => Live { table: ActionTable::fetch(&self.state.conn, paths).await },
            _ => Live::default(),
        };
        Sources { live, atspi: reads.atspi, gtk3: reads.gtk3.is_some() }
    }

    /// One snapshot of the frame context: the source, the name, the menus
    /// and the focus generation all of one focus change.
    pub(super) async fn snapshot(&self) -> FrameContext {
        self.state.frame.lock().await.clone()
    }

    /// Records `items`, sent to the extension for the focus `generation`,
    /// as offered (see `crate::offered`).
    pub(super) fn offer(&self, generation: u64, items: &[MenuItem]) {
        self.state.offered.lock().unwrap().record(generation, items);
    }

    /// The frame for `ctx`, its exported source read now, or built from
    /// `reads`.
    pub(super) async fn frame_from(&self, ctx: &FrameContext, moment: Moment, reads: &Reads) -> Frame {
        let exported = match ctx.step {
            Step::Exported => self.source_menus(ctx, moment).await.0,
            _ => vec![],
        };
        build_frame(ctx, reads, exported)
    }
}

/// The frame for `ctx` with `reads`, and `exported`, its exported source's
/// menus as read (step 2 only).
pub(super) fn build_frame(ctx: &FrameContext, reads: &Reads, exported: Vec<Item>) -> Frame {
    let menus = match ctx.step {
        Step::Gtk3 => reads.gtk3.clone().unwrap_or_else(|| ctx.menus.clone()),
        Step::Harvest => ctx.harvest.as_ref().map(|h| h.menus.clone()).unwrap_or_default(),
        Step::Exported => exported,
        Step::Curated | Step::Standard => ctx.menus.clone(),
    };
    let layout = match ctx.step {
        Step::Harvest => layout_menus(ctx.harvest.as_deref(), reads.atspi.as_ref()),
        _ => vec![],
    };
    let input = FrameInput {
        app_name: ctx.app_name.clone(),
        menus,
        layout,
        homepage: ctx.homepage.clone(),
        convention: ctx.convention,
    };
    frame::build(&input)
}

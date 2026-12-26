//! Menu resolution on focus (`crate::resolve`): the first step that applies
//! for the focused window wins, and its inputs are kept in the frame
//! context. Every call into the app is bounded (S1-2); a source that does
//! not answer in time is missing, and the next step is tried.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use crate::actions::standard::standard_app_menu;
use crate::config::accels::{self, AccelDirs};
use crate::config::curated::{find_curated, MenuDirs};
use crate::atspi::gtk3::Gtk3Menu;
use crate::harvest::AppDraft;
use crate::daemon::harvests::{Got, FOCUS_WAIT};
use crate::frame::Convention;
use crate::resolve::avail::{is_atspi, uses};
use crate::resolve::harvested::Harvested;
use crate::resolve::{gtk3, pick, Step};
use crate::state::{FrameContext, MenuSource, State};
use crate::menu::Item;
use super::frame_source::Moment;
use super::late_reads::{emit_menus_changed, installed_where, Kept};
use super::updates::Pending;

use super::Daemon;

/// What resolution logs, once per focus, when the export has no items.
pub(crate) const FELL_THROUGH: &str = "the exported menu has no items: resolving as if the app exported none";

/// What resolution gives the focus besides its context.
pub(super) struct Resolved {
    /// The AT-SPI reads it started, still running.
    pub(super) pending: Option<Pending>,
    /// Step 2's menus, as read for the frame: the focus's reply is built
    /// from them, without reading the export again.
    pub(super) exported: Option<Vec<Item>>,
}

impl Resolved {
    /// A step other than 2 won, with the reads it started.
    fn reads(pending: Option<Pending>) -> Self {
        Resolved { pending, exported: None }
    }
}

/// Overrides the shipped menus directory (packaging, and the tests).
pub(crate) const SHIPPED_ENV: &str = "SNAKE_SHIPPED_MENUS_DIR";

/// Where curated menus and `names.json` are read: the user's directory,
/// then the shipped one (`SHIPPED_ENV` when set).
pub(crate) fn menu_dirs() -> MenuDirs {
    let mut dirs = MenuDirs::standard();
    if let Some(dir) = std::env::var_os(SHIPPED_ENV).filter(|d| !d.is_empty()) {
        dirs.shipped = Some(PathBuf::from(dir));
    }
    dirs
}

/// A harvest as step 4 uses it, with the accelerator table's entry for
/// the app's binary (by its build-id) when there is one. Table files
/// that cannot be used are logged and skipped.
fn harvested(draft: &AppDraft, app_id: &str) -> Harvested {
    let build_id = draft.identity.build_id.as_deref();
    let found = accels::find(app_id, build_id, &AccelDirs::standard());
    for e in &found.errors {
        eprintln!("  [accels] skipped: {e}");
    }
    if found.table.is_some() || !found.stale.is_empty() {
        println!("  [accels] {app_id}: {}", found.describe(build_id));
    }
    Harvested::with_keys(draft, Some(app_id), found.table.as_ref().map(|(_, b)| b))
}

impl Daemon {
    /// Fills `ctx` (its window, name and action paths set) by the first
    /// resolution step that applies. `source` is the window's exported
    /// menu, as `pick_source` found it, read here for step 2. Never waits
    /// for an AT-SPI read (R4-1): the reads it starts are returned, still
    /// running, for `watch_reads`.
    pub(super) async fn resolve(&self, ctx: &mut FrameContext, dirs: &MenuDirs, source: MenuSource) -> Resolved {
        let app_id = ctx.window.app_id.clone();
        ctx.origin = ctx.generation;
        // 1. A curated menu, whole.
        let lookup = find_curated(&app_id, Some(&ctx.app_name), dirs);
        for e in &lookup.errors {
            eprintln!("  [curated] skipped: {e}");
        }
        if let Some(curated) = lookup.curated {
            println!("  [resolve] curated: {}", curated.path.display());
            ctx.step = Step::Curated;
            ctx.convention = Convention::Gtk;
            ctx.menus = curated.menus;
            if uses(&ctx.menus, &is_atspi) && self.a11y_usable(ctx).await {
                let actions = Some(self.state.a11y.focus_actions(&ctx.window));
                return Resolved::reads(Some(Pending { menus: None, actions, harvest: None }));
            }
            return Resolved::reads(None);
        }
        // 2. The app's exported menu, read now. One with no items is no
        // export (G2): the steps below apply, as if the app exported
        // nothing, and install watches it for its fill.
        if !matches!(source, MenuSource::None) {
            ctx.step = Step::Exported;
            ctx.convention = exported_convention(&source);
            ctx.source = source;
            let (menus, empty) = self.source_menus(ctx, Moment::Focus).await;
            if !empty {
                return Resolved { pending: None, exported: Some(menus) };
            }
            println!("  [resolve] {FELL_THROUGH}");
            ctx.empty_export = std::mem::take(&mut ctx.source);
        }
        // 3 and 4 read the window through AT-SPI (when it is running) and
        // the app's own files. The reads start at once and are not waited
        // for; the extension's refetch after their update uses what they
        // gave instead of reading again.
        let on = self.a11y_usable(ctx).await;
        let kept = self.take_kept(ctx).await.filter(|_| on);
        let a11y = &self.state.a11y;
        let actions = (kept.is_none() && on).then(|| a11y.focus_actions(&ctx.window));
        let draft = self.harvest(ctx.generation, &app_id).await;
        // G1 once the harvest says whether the binary can have GTK3 menus
        // (R4-3); the frame waits for neither.
        let menus = match &actions {
            Some(_) if gtk3_reader_applies(draft.as_deref()) => Some(a11y.focus_menus(&ctx.window)),
            Some(_) => {
                println!("  [gtk3] not read: the binary links GTK 4 and not GTK 3");
                None
            }
            None => None,
        };
        let harvest = draft.map(|draft| Arc::new(harvested(&draft, &app_id)));
        let reads = match kept {
            Some((origin, reads)) => {
                println!("  [resolve] the refetch snake asked for: {}", if reads.is_some() { "using the focus's AT-SPI reads" } else { "the focus's AT-SPI reads still run" });
                ctx.origin = origin;
                reads.map_or((None, None), |k| (k.menus, k.actions))
            }
            None => (None, None),
        };
        self.pick_step(ctx, reads.0.as_deref(), reads.1, harvest.clone()).await;
        Resolved::reads(actions.map(|actions| Pending { menus, actions: Some(actions), harvest }))
    }

    /// Steps 3 to 5 for `ctx` from what was read of the window: its GTK3
    /// menus and its AT-SPI actions (None when not read, or not readable),
    /// and the harvest.
    pub(super) async fn pick_step(&self, ctx: &mut FrameContext, menus: Option<&[Gtk3Menu]>, live: Option<BTreeSet<String>>, harvest: Option<Arc<Harvested>>) {
        // AT-SPI found the window's application: either read answered.
        let atspi_app = menus.is_some() || live.is_some();
        let gtk3_menus = gtk3::menus_of(menus.unwrap_or_default(), ctx.window.pid);
        ctx.step = pick(&gtk3_menus, harvest.as_deref(), live.as_ref());
        ctx.convention = Convention::Gtk;
        (ctx.menus, ctx.harvest, ctx.focus_actions) = (vec![], None, None);
        match ctx.step {
            // 3. GTK3 in-tree menus.
            Step::Gtk3 => {
                println!("  [resolve] gtk3: {} menus", gtk3_menus.len());
                ctx.menus = gtk3_menus;
            }
            // 4. The GTK4 harvest and the layout table.
            Step::Harvest => {
                println!("  [resolve] harvest: {} menus, AT-SPI {}", harvest.as_ref().map_or(0, |h| h.menus.len()), live.as_ref().map_or("not read".into(), |a| format!("{} actions", a.len())));
                ctx.harvest = harvest;
                ctx.focus_actions = live;
            }
            // 5. The standard app menu and the defaults.
            _ => {
                println!("  [resolve] standard menu");
                (ctx.menus, ctx.convention) = standard_app_menu(&self.state.conn, ctx.actions.as_ref(), atspi_app).await;
                println!("  [resolve] keystroke convention: {:?}", ctx.convention);
            }
        }
    }

    /// When this FocusChanged is the refetch snake asked for
    /// (`late_reads`): its focus's origin and the reads kept for it.
    /// Whatever was kept is dropped otherwise.
    async fn take_kept(&self, ctx: &FrameContext) -> Option<(u64, Option<Kept>)> {
        let current = self.state.frame.lock().await.clone();
        self.state.late_reads.lock().unwrap().take_for(ctx.generation, &ctx.window, &current)
    }

    /// Whether AT-SPI may be used for the focus: the window has a pid, and
    /// the accessibility bus is already running (snake never starts it).
    async fn a11y_usable(&self, ctx: &mut FrameContext) -> bool {
        ctx.a11y = ctx.window.pid != 0 && self.state.a11y.is_on().await;
        if !ctx.a11y {
            println!("  [resolve] AT-SPI not used (no pid, or the accessibility bus is not running)");
        }
        ctx.a11y
    }

    /// The app's harvest, waited for at most `FOCUS_WAIT`. One that ends
    /// later raises MenusChanged if focus `generation` is still current
    /// and still on step 5, so the bar is read again with it.
    async fn harvest(&self, generation: u64, app_id: &str) -> Option<Arc<crate::harvest::AppDraft>> {
        let state = self.state.clone();
        let on_late = move || {
            let handle = state.tokio_handle.clone();
            handle.spawn(async move { late_harvest(state, generation).await });
        };
        match self.state.harvests.get(app_id, FOCUS_WAIT, on_late).await {
            Got::Ready(draft) => draft,
            Got::Pending => {
                println!("  [resolve] harvest of {app_id} not ready: step 5 for now");
                None
            }
        }
    }
}

/// Whether G1's GTK3 menu reader applies to an app whose harvest, ready
/// at focus, is `draft` (R4-3): not when its binary links GTK 4 and not
/// GTK 3 (no GTK3 menu to read). When the harvest is not ready, or there
/// is none, it applies, as for a GTK3 binary, one linking both, or one
/// linking neither itself.
pub(crate) fn gtk3_reader_applies(draft: Option<&AppDraft>) -> bool {
    !draft.is_some_and(|d| d.toolkit.gtk4_only())
}

/// An exported menu's convention (R2-2): a GMenuModel app is a GTK app; a
/// dbusmenu app (Qt, Electron, ...) is unknown, its own items and
/// accelerators aside.
pub(crate) fn exported_convention(source: &MenuSource) -> Convention {
    match source {
        MenuSource::GMenuModel { .. } => Convention::Gtk,
        MenuSource::Dbusmenu { .. } | MenuSource::None => Convention::Unknown,
    }
}

async fn late_harvest(state: State, generation: u64) {
    let Some(current) = installed_where(&state, generation, |seq, current| late_harvest_applies(seq, current, generation)).await else {
        return;
    };
    // The refetch uses the focus's AT-SPI reads, as after their update.
    if !state.late_reads.lock().unwrap().arm(current.origin, &current.window) {
        println!("  [harvest] ready after the bar was built: the refetch is already due");
        return;
    }
    println!("  [harvest] ready after the bar was built: emitting MenusChanged");
    emit_menus_changed(&state).await;
}

/// Whether a harvest that ended after focus `generation` stopped waiting
/// for it should have the bar read again: that focus is still the latest
/// (`seq`), installed (`current`), and on step 5, the step a missing
/// harvest gave it. Any other step did not depend on the harvest.
fn late_harvest_applies(seq: u64, current: &FrameContext, generation: u64) -> bool {
    super::late_reads::current_on(seq, current, generation, Step::Standard)
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;

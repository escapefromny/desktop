use std::sync::atomic::Ordering;

use crate::actions::ActionPaths;
use crate::atspi::WindowInfo;
use crate::chords::accel::frame_accels;
use crate::chords::cache::App;
use crate::config::app_name::app_name;
use crate::frame::homepage::{find_homepage, metainfo_dirs};
use crate::model::MenuResponse;
use crate::state::{FrameContext, MenuSource};
use crate::menu::Item;
use crate::watch::{cancel_layout_watch, start_actions_watch, start_fill_watch, start_layout_watch};

use super::frame_source::{build_frame, Moment, Reads};
use super::resolve::menu_dirs;
use super::Daemon;

// The body of the FocusChanged D-Bus method, moved out of the #[interface]
// block so that src/daemon/mod.rs stays under ~300 lines.
impl Daemon {
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn handle_focus_changed(
        &self,
        app_id: &str,
        title: &str,
        window_id: u32,
        pid: u32,
        bus_name: &str,
        menubar_path: &str,
        app_menu_path: &str,
        app_actions_path: &str,
        win_actions_path: &str,
    ) -> String {
        println!("\n[focus] → {} ({}) bus={} wid={} pid={}", title, app_id, bus_name, window_id, pid);

        let dirs = menu_dirs();
        // names.json is read for the app's name below; the extension's
        // copy of the overrides follows any change (B1-17).
        self.refresh_display_names(&dirs).await;
        let app_name = app_name(app_id, &dirs);

        // No lock is held while the app is asked anything: focus changes
        // and menu opens for other apps go on meanwhile. The new context
        // is installed at the end, in one step, unless a later focus
        // change got there first.
        let generation = {
            let mut started = self.state.focus_started.lock().unwrap();
            let generation = self.state.focus_seq.fetch_add(1, Ordering::SeqCst) + 1;
            *started = (generation, window_id);
            generation
        };
        let source = self
            .pick_source(window_id, pid, bus_name, menubar_path, app_menu_path, app_actions_path, win_actions_path)
            .await;
        let mut ctx = FrameContext {
            generation,
            window_id,
            app_name: app_name.clone(),
            homepage: find_homepage(app_id, &metainfo_dirs()),
            actions: ActionPaths::from_focus(bus_name, app_actions_path, win_actions_path),
            window: WindowInfo { window_id, pid, app_id: app_id.into(), title: title.into() },
            ..FrameContext::default()
        };
        // The first resolution step that applies (crate::resolve). Every
        // call into the app on the way is bounded (S1-2), and no AT-SPI
        // read is waited for (R4-1).
        let resolved = self.resolve(&mut ctx, &dirs, source).await;
        println!("  [resolve] step: {}", ctx.step.name());
        if !self.install(&ctx).await {
            println!("  (superseded by a later focus change)");
        }

        let (frame, response) = self.reply_with(&ctx, resolved.exported).await;
        println!("  [frame] {:?}", frame.keys());
        // Looked up in the background, for the menus' opens (C1).
        self.state.chords.prefetch(&App::of(app_id), &frame_accels(&frame));
        self.offer(generation, &response.items);
        // The reads' update, if they change this reply (R4-1).
        if let Some(pending) = resolved.pending {
            self.watch_reads(&ctx, pending);
        }
        response.to_json()
    }

    /// What FocusChanged returns for `ctx`, and the frame it shows.
    pub(super) async fn focus_reply(&self, ctx: &FrameContext) -> (crate::frame::Frame, MenuResponse) {
        self.reply_with(ctx, None).await
    }

    /// `focus_reply`, from step 2's menus as resolution read them when it
    /// did (`exported`), else reading the source now. An export with no
    /// items (G2) asks for no retries, as if the app exported nothing: its
    /// watch tells the extension when it fills (RB3-1).
    async fn reply_with(&self, ctx: &FrameContext, exported: Option<Vec<Item>>) -> (crate::frame::Frame, MenuResponse) {
        let reads = Reads::on_focus(ctx);
        let frame = match exported {
            Some(menus) => build_frame(ctx, &reads, menus),
            None => self.frame_from(ctx, Moment::Focus, &reads).await,
        };
        let items = frame.top_level();
        (frame, MenuResponse { app_name: ctx.app_name.clone(), items })
    }

    /// Makes `ctx` the focused app's context, with its source watched for
    /// changes, unless a later focus change is already installed. Nothing
    /// offered for the previous focus can run from then on, unless `ctx`
    /// only refreshes it (S1-15), and its wait for a late reply (S1-10)
    /// ends. The frame lock is held only for these local steps.
    async fn install(&self, ctx: &FrameContext) -> bool {
        let mut current = self.state.frame.lock().await;
        if current.generation > ctx.generation {
            return false;
        }
        self.watch_source(ctx).await;
        // A late reply for the previous focus can no longer change the bar.
        self.state.late.lock().unwrap().supersede(ctx.generation);
        self.state.offered.lock().unwrap().refocus(&current, ctx);
        *current = ctx.clone();
        true
    }

    /// Picks the window's exported menu: the dbusmenu hauk told of for the
    /// window, one registered with its id, then with its pid (the last
    /// one), then GMenuModel.
    #[allow(clippy::too_many_arguments)]
    async fn pick_source(
        &self,
        window_id: u32,
        pid: u32,
        bus_name: &str,
        menubar_path: &str,
        app_menu_path: &str,
        app_actions_path: &str,
        win_actions_path: &str,
    ) -> MenuSource {
        // Prefer dbusmenu — apps that register via RegisterWindow explicitly
        // opt in, and dbusmenu bakes enabled state into item properties.
        let by_wid = match self.state.window_menus.get(window_id) {
            Some(reg) => Some(reg),
            None => self.state.registrations.lock().await.get(&window_id).cloned(),
        };
        let by_pid = || async {
            if pid == 0 {
                return None;
            }
            let regs = self.state.pid_registrations.lock().await;
            regs.get(&pid).and_then(|r| r.last()).map(|(_, reg)| reg.clone())
        };
        let reg = match by_wid {
            Some(reg) => {
                println!("  [dbusmenu] matched by wid={}", window_id);
                Some(reg)
            }
            None => by_pid().await.inspect(|_| println!("  [dbusmenu] matched by pid={}", pid)),
        };
        if let Some(reg) = reg {
            return MenuSource::Dbusmenu {
                sender: reg.sender.clone(),
                object_path: reg.menu_object_path.clone(),
            };
        }

        let menu_path = if !menubar_path.is_empty() { menubar_path } else { app_menu_path };
        if !bus_name.is_empty() && !menu_path.is_empty() {
            return MenuSource::GMenuModel {
                bus_name: bus_name.into(),
                menubar_path: menu_path.into(),
                app_actions_path: app_actions_path.into(),
                win_actions_path: win_actions_path.into(),
            };
        }
        if !bus_name.is_empty() {
            println!("  (bus name present but no menu paths, falling through to defaults)");
        }
        MenuSource::None
    }

    /// Watches `ctx`'s source for changes (layout, action state), keeping
    /// the current watch when it already is this source's. An export with
    /// no items (G2) is watched for its fill instead: a dbusmenu by its
    /// layout signals, as any, read once more when they are matched; a
    /// GMenuModel by holding a subscription (`start_fill_watch`). Either
    /// refreshes once if the fill landed before the watch (RB3-1). No call
    /// to the app here: the watch tasks make theirs, bounded.
    async fn watch_source(&self, ctx: &FrameContext) {
        if let (MenuSource::None, MenuSource::GMenuModel { bus_name, menubar_path, .. }) = (&ctx.source, &ctx.empty_export) {
            let key = format!("gmenu-fill:{}:{}", bus_name, menubar_path);
            if self.watch_changed(&key).await {
                let daemon_conn = self.daemon_conn().await;
                let (conn, rt) = (self.state.conn.clone(), self.state.tokio_handle.clone());
                let handle = start_fill_watch(conn, daemon_conn, bus_name.clone(), menubar_path.clone(), rt);
                self.set_watch(key, handle).await;
            }
            return;
        }
        let source = if ctx.source == MenuSource::None { &ctx.empty_export } else { &ctx.source };
        match source {
            MenuSource::Dbusmenu { sender, object_path } => {
                let key = format!("dbus:{}:{}", sender, object_path.as_str());
                if self.watch_changed(&key).await {
                    let daemon_conn = self.daemon_conn().await;
                    let handle = start_layout_watch(
                        self.state.conn.clone(),
                        daemon_conn,
                        sender.clone(),
                        object_path.as_str().to_string(),
                        ctx.source == MenuSource::None,
                        self.state.tokio_handle.clone(),
                    );
                    self.set_watch(key, handle).await;
                }
            }
            MenuSource::GMenuModel { bus_name, menubar_path, app_actions_path, win_actions_path } => {
                // Watch for action state changes (enabled, toggles) — only if source changed.
                // The menubar path too: appmenu-gtk-module's unity.* actions live there (RB2-7).
                let watch_paths: Vec<String> = [app_actions_path, win_actions_path, menubar_path]
                    .iter()
                    .filter(|p| !p.is_empty())
                    .map(|p| p.to_string())
                    .collect();
                let key = format!("gmenu:{}:{}", bus_name, menubar_path);
                if self.watch_changed(&key).await {
                    let daemon_conn = self.daemon_conn().await;
                    let handle = start_actions_watch(
                        self.state.conn.clone(),
                        daemon_conn,
                        bus_name.to_string(),
                        watch_paths,
                        self.state.tokio_handle.clone(),
                    );
                    self.set_watch(key, handle).await;
                }
            }
            MenuSource::None => cancel_layout_watch(&self.state).await,
        }
    }

    // Don't unconditionally cancel the watch on focus — if we're already
    // watching the right source, tearing it down and re-creating just
    // stacks AddMatch rules on the bus (they survive task abort).
    async fn watch_changed(&self, key: &str) -> bool {
        *self.state.layout_watch_key.lock().await != key
    }

    async fn set_watch(&self, key: String, handle: tokio::task::JoinHandle<()>) {
        cancel_layout_watch(&self.state).await;
        *self.state.layout_watch_cancel.lock().await = Some(handle);
        *self.state.layout_watch_key.lock().await = key;
    }

    async fn daemon_conn(&self) -> zbus::Connection {
        self.state.daemon_conn.lock().await.clone().unwrap_or(self.state.conn.clone())
    }
}

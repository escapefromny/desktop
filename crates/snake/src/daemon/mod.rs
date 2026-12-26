pub(crate) mod a11y;
mod focus;
mod frame_source;
pub(crate) mod harvests;
pub(crate) mod late;
pub(crate) mod late_reads;
pub(crate) mod names;
mod resolve;
pub(crate) mod route;
mod updates;

use std::collections::HashMap;

use zbus::interface;

use crate::chords::cache::App;
use crate::config;
use crate::config::borders::BorderDirs;
use crate::dbusmenu::fetch_dbusmenu_submenu;
use crate::frame;
use crate::gmenu::fetch_gmenu_submenu;
use crate::model::MenuResponse;
use frame_source::Moment;
use crate::state::{FrameContext, MenuSource, State};

// ---------------------------------------------------------------------------
// Daemon interface — com.escapefromny.snake
// ---------------------------------------------------------------------------

pub(crate) struct Daemon {
    pub(crate) state: State,
}

#[interface(name = "com.escapefromny.snake")]
impl Daemon {
    /// Signal emitted when the current app's menu layout changes.
    /// The extension should re-call FocusChanged to get fresh IDs.
    #[zbus(signal)]
    pub(crate) async fn menus_changed(ctxt: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;

    /// The `names.json` overrides (B1-17): app id, lowercased → the name
    /// snake gives the app, the user's entries over the shipped ones. Read
    /// again on every FocusChanged; PropertiesChanged carries a change.
    #[zbus(property)]
    async fn display_names(&self) -> HashMap<String, String> {
        self.state.display_names.get().into_iter().collect()
    }

    /// Called by the extension when focus changes.
    /// Returns JSON of top-level menu items.
    async fn focus_changed(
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
        self.handle_focus_changed(
            app_id,
            title,
            window_id,
            pid,
            bus_name,
            menubar_path,
            app_menu_path,
            app_actions_path,
            win_actions_path,
        )
        .await
    }

    /// Fetch children of a submenu on demand (always fresh).
    async fn open_submenu(&self, submenu_id: &str) -> String {
        println!("[submenu] Opening: {}", submenu_id);

        // One snapshot: the menu is read from, and its ids offered for,
        // the same focus.
        let ctx = self.snapshot().await;
        let mut response = self.submenu(&ctx, submenu_id).await;
        // The chords cabbie maps to the accelerators shown (C1).
        let app = App::of(&ctx.window.app_id);
        self.state.chords.decorate(&app, ctx.generation, &mut response.items).await;
        self.offer(ctx.generation, &response.items);
        response.to_json()
    }

    /// Invoke a menu item action. Returns "" or, when the item's action
    /// could not be sent and its keystroke does the same (A1-11), that
    /// keystroke, which the extension sends. Older extensions ignore the
    /// reply.
    async fn activate_item(&self, item_id: &str, action: &str) -> String {
        println!("[activate] id={} action={}", item_id, action);

        self.route_activation(item_id, action).await.unwrap_or_default()
    }

    /// Resolve a border config for the focused app/window.
    ///
    /// Returns a JSON object string with the merged config. Empty `{}` if no
    /// file, the user's or the shipped one, has an entry for the window —
    /// the extension treats that as "use GSettings defaults."
    async fn get_border_config(&self, app_id: &str, wm_class: &str) -> String {
        println!("[escapefromny] GetBorderConfig: app_id={} wm_class={}", app_id, wm_class);

        config::borders::border_config(app_id, wm_class, &resolve::menu_dirs(), &BorderDirs::standard()).to_json()
    }
}

impl Daemon {
    /// The items of `submenu_id` for the focus `ctx` belongs to: a frame
    /// menu built fresh (enabled and toggle state live), or a nested menu
    /// of the app's exported source.
    async fn submenu(&self, ctx: &FrameContext, submenu_id: &str) -> MenuResponse {
        if submenu_id.starts_with(frame::PREFIX) {
            let reads = self.open_reads(ctx).await;
            let frame = self.frame_from(ctx, Moment::Open, &reads).await;
            let avail = self.availability(ctx, &frame, submenu_id, reads).await;
            let items = frame.render(submenu_id, &avail).unwrap_or_else(|| {
                eprintln!("  [frame] no menu {}", submenu_id);
                vec![]
            });
            println!("  [frame] {} items", items.len());
            return MenuResponse::of(items);
        }

        match &ctx.source {
            MenuSource::GMenuModel { bus_name, menubar_path, app_actions_path, win_actions_path } => {
                // submenu_id format: "g:GROUP_ID"
                let group_id: u32 = submenu_id
                    .strip_prefix("g:")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);

                let response = fetch_gmenu_submenu(
                    &self.state.conn,
                    bus_name,
                    menubar_path,
                    group_id,
                    app_actions_path,
                    win_actions_path,
                )
                .await;
                println!("  [gmenu] {} items", response.items.len());
                response
            }
            MenuSource::Dbusmenu { sender, object_path } => {
                // submenu_id format: "d:ITEM_ID"
                let parent_id: i32 = submenu_id
                    .strip_prefix("d:")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);

                let response = fetch_dbusmenu_submenu(
                    &self.state.conn,
                    sender,
                    object_path.as_str(),
                    parent_id,
                )
                .await;
                println!("  [dbusmenu] {} items", response.items.len());
                response
            }
            MenuSource::None => {
                println!("  (no active menu source)");
                MenuResponse::empty()
            }
        }
    }
}

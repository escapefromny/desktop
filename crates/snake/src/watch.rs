use zbus::Connection;

use crate::daemon::Daemon;
use crate::dbusmenu::fetch_dbusmenu_toplevel;
use crate::menu::wire::Origin;
use crate::resolve::exported::has_items;
use crate::state::State;

mod fill;

pub(crate) use fill::start_fill_watch;

/// Subscribe to dbusmenu LayoutUpdated signal and emit MenusChanged on our daemon.
///
/// With `recheck` (an export that had no items on focus, G2), the layout
/// is read once more when the signals are matched, and MenusChanged is
/// emitted if it has items now: a fill that landed between the read on
/// focus and the match raised a LayoutUpdated nobody heard (RB3-1). One
/// bounded call (S1-9), not a poll.
pub(crate) fn start_layout_watch(
    conn: Connection,
    daemon_conn: Connection,
    sender: String,
    object_path: String,
    recheck: bool,
    rt: tokio::runtime::Handle,
) -> tokio::task::JoinHandle<()> {
    rt.spawn(async move {
        use futures_lite::stream::StreamExt;

        // Watch for both LayoutUpdated (full rebuild) and ItemsPropertiesUpdated (in-place changes)
        for member in ["LayoutUpdated", "ItemsPropertiesUpdated"] {
            let rule = format!(
                "type='signal',interface='com.canonical.dbusmenu',member='{}',sender='{}',path='{}'",
                member, sender, object_path
            );
            if let Err(e) = conn
                .call_method(
                    Some("org.freedesktop.DBus"),
                    "/org/freedesktop/DBus",
                    Some("org.freedesktop.DBus"),
                    "AddMatch",
                    &(&rule,),
                )
                .await
            {
                eprintln!("  [layout-watch] AddMatch for {} failed: {}", member, e);
                return;
            }
        }

        println!("  [layout-watch] watching {} {}", sender, object_path);

        // Listen for signals on the connection
        let mut stream = zbus::MessageStream::from(&conn);
        if recheck {
            let filled = fetch_dbusmenu_toplevel(&conn, &sender, &object_path, false).await;
            if filled.is_ok_and(|read| has_items(&read.items, Origin::Dbusmenu)) {
                println!("  [layout-watch] the menu has items now, emitting MenusChanged");
                menus_changed(&daemon_conn, "layout-watch").await;
            }
        }
        while let Ok(Some(msg)) = stream.try_next().await {
            let header = msg.header();
            let is_dbusmenu = header.interface().map(|i| i.as_str()) == Some("com.canonical.dbusmenu");
            let member = header.member().map(|m| m.as_str());

            if is_dbusmenu && matches!(member, Some("LayoutUpdated") | Some("ItemsPropertiesUpdated")) {
                println!("  [layout-watch] {} received, emitting MenusChanged", member.unwrap_or("?"));

                // Emit our MenusChanged signal — extension will re-fetch
                let ctxt = match zbus::object_server::SignalEmitter::new(&daemon_conn, "/com/escapefromny/snake") {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("  [layout-watch] SignalEmitter failed: {}", e);
                        continue;
                    }
                };
                let _ = Daemon::menus_changed(&ctxt).await;
            }
        }
    })
}

/// Cancel the current layout watch if any.
pub(crate) async fn cancel_layout_watch(state: &State) {
    let mut handle = state.layout_watch_cancel.lock().await;
    if let Some(h) = handle.take() {
        h.abort();
    }
    *state.layout_watch_key.lock().await = String::new();
}

/// Subscribe to org.gtk.Actions.Changed on app/win/menubar paths.
/// Emits MenusChanged when action states change (enabled, toggle, etc.).
/// The menubar path is watched because appmenu-gtk-module serves its
/// `unity.*` actions there (RB2-7, RB2-4); for a GTK app it serves no
/// actions, and the subscription is only a match rule with the bus, never
/// a call into the app. Snake still never describes that path (F3).
pub(crate) fn start_actions_watch(
    conn: Connection,
    daemon_conn: Connection,
    bus_name: String,
    paths: Vec<String>,
    rt: tokio::runtime::Handle,
) -> tokio::task::JoinHandle<()> {
    rt.spawn(async move {
        use futures_lite::stream::StreamExt;

        // Subscribe to Changed signal on each action path
        for path in &paths {
            let rule = format!(
                "type='signal',interface='org.gtk.Actions',member='Changed',sender='{}',path='{}'",
                bus_name, path
            );
            if let Err(e) = conn
                .call_method(
                    Some("org.freedesktop.DBus"),
                    "/org/freedesktop/DBus",
                    Some("org.freedesktop.DBus"),
                    "AddMatch",
                    &(&rule,),
                )
                .await
            {
                eprintln!("  [actions-watch] AddMatch failed for {}: {}", path, e);
            } else {
                println!("  [actions-watch] watching {}", path);
            }
        }

        let mut stream = zbus::MessageStream::from(&conn);
        while let Ok(Some(msg)) = stream.try_next().await {
            let header = msg.header();
            if header.member().map(|m| m.as_str()) == Some("Changed")
                && header.interface().map(|i| i.as_str()) == Some("org.gtk.Actions")
            {
                println!("  [actions-watch] Changed signal received, emitting MenusChanged");
                let ctxt = match zbus::object_server::SignalEmitter::new(&daemon_conn, "/com/escapefromny/snake") {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("  [actions-watch] SignalEmitter failed: {}", e);
                        continue;
                    }
                };
                let _ = Daemon::menus_changed(&ctxt).await;
            }
        }
    })
}

/// Emits our MenusChanged: the extension reads the bar again. `watch`
/// names the watch in the log.
pub(crate) async fn menus_changed(daemon_conn: &Connection, watch: &str) {
    match zbus::object_server::SignalEmitter::new(daemon_conn, "/com/escapefromny/snake") {
        Ok(ctxt) => {
            let _ = Daemon::menus_changed(&ctxt).await;
        }
        Err(e) => eprintln!("  [{watch}] SignalEmitter failed: {e}"),
    }
}

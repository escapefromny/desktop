//! The fill watch on an exported GMenuModel menubar the focus fell
//! through (gtk4-inject-r3 G2).

use std::collections::BTreeSet;

use zbus::{Connection, MatchRule};

use crate::app_call::{bounded, APP_CALL_TIMEOUT};
use crate::gmenu::{first_level, Groups, GtkMenusProxy};
use crate::menu::wire::Origin;
use crate::resolve::exported::has_items;

use super::menus_changed;

/// Watches an exported GMenuModel menubar that had no items on focus
/// (gtk4-inject-r3 G2) for the app filling it, as the gtk4-menus module
/// does after the window maps: on org.gtk.Menus.Changed it emits
/// MenusChanged, and the extension's refetch reads the export again.
///
/// GLib's exporter sends Changed only for the groups some client has
/// subscribed to (Start without End; snake ends every read it makes), so
/// the watch holds a subscription: to group 0, and to the groups group 0
/// links (its menus and sections). It is ended (End, sent without waiting
/// for a reply) when the watch stops: cancelled for another source, or
/// replaced by the usual watch once the export has items. Start is
/// bounded (S1-9); an app that answers it late is still ended.
///
/// The menus the Start replies carry are judged as the read on focus is
/// (`has_items`): if they have items, the fill landed between that read
/// and the subscription, when no Changed was sent to anyone, so the watch
/// emits MenusChanged once for it (RB3-1).
pub(crate) fn start_fill_watch(
    conn: Connection,
    daemon_conn: Connection,
    bus_name: String,
    menubar_path: String,
    rt: tokio::runtime::Handle,
) -> tokio::task::JoinHandle<()> {
    let ends = rt.clone();
    rt.spawn(async move {
        use futures_lite::stream::StreamExt;

        // Matched before subscribing, so no Changed after the Start is
        // missed. The match is removed with the stream.
        let rule = match fill_rule(&bus_name, &menubar_path) {
            Ok(rule) => rule,
            Err(e) => return eprintln!("  [fill-watch] no match rule for {bus_name} {menubar_path}: {e}"),
        };
        let mut stream = match zbus::MessageStream::for_match_rule(rule, &conn, None).await {
            Ok(stream) => stream,
            Err(e) => return eprintln!("  [fill-watch] AddMatch failed: {e}"),
        };
        let Some(proxy) = menus_proxy(&conn, &bus_name, &menubar_path).await else { return };
        let mut held = Held { proxy, groups: vec![], rt: ends };
        let mut seen = held.subscribe(vec![0]).await;
        let linked: BTreeSet<u32> = seen.iter().flat_map(|(_, _, items)| items).filter_map(linked_group).filter(|g| *g != 0).collect();
        seen.extend(held.subscribe(linked.into_iter().collect()).await);
        println!("  [fill-watch] watching {} {} (groups {:?})", bus_name, menubar_path, held.groups);
        if has_items(&first_level(&seen), Origin::GMenu) {
            println!("  [fill-watch] the exported menu has items now, emitting MenusChanged");
            menus_changed(&daemon_conn, "fill-watch").await;
        }

        while let Some(Ok(_)) = stream.next().await {
            println!("  [fill-watch] the exported menu changed, emitting MenusChanged");
            menus_changed(&daemon_conn, "fill-watch").await;
        }
    })
}

/// org.gtk.Menus.Changed from `bus_name` on `menubar_path`.
fn fill_rule(bus_name: &str, menubar_path: &str) -> zbus::Result<MatchRule<'static>> {
    Ok(MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(bus_name.to_owned())?
        .interface("org.gtk.Menus")?
        .member("Changed")?
        .path(menubar_path.to_owned())?
        .build())
}

async fn menus_proxy(conn: &Connection, bus_name: &str, menubar_path: &str) -> Option<GtkMenusProxy<'static>> {
    let builder = GtkMenusProxy::builder(conn).destination(bus_name.to_owned()).ok()?.path(menubar_path.to_owned()).ok()?;
    builder.build().await.map_err(|e| eprintln!("  [fill-watch] proxy failed: {e}")).ok()
}

/// The group a menu item's submenu or section is in, if it links one.
fn linked_group(item: &std::collections::HashMap<String, zbus::zvariant::OwnedValue>) -> Option<u32> {
    [":submenu", ":section"]
        .iter()
        .find_map(|key| item.get(*key).and_then(|v| <(u32, u32)>::try_from(v.clone()).ok()))
        .map(|(group, _)| group)
}

/// The groups the fill watch subscribed to, ended when it is dropped
/// (the watch task aborted, or ended).
struct Held {
    proxy: GtkMenusProxy<'static>,
    groups: Vec<u32>,
    rt: tokio::runtime::Handle,
}

impl Held {
    /// Subscribes to `groups`, bounded: their menus, or none when the app
    /// refused or did not answer in time. A group is recorded for its End
    /// before its Start is sent, so a Start the watch stops waiting for (or
    /// is aborted in) is ended after it, in order; one the app refused has
    /// no subscription to end.
    async fn subscribe(&mut self, groups: Vec<u32>) -> Groups {
        if groups.is_empty() {
            return vec![];
        }
        let before = self.groups.len();
        self.groups.extend(&groups);
        match bounded(self.proxy.start(groups.clone())).await {
            Ok(Ok(menus)) => menus,
            Ok(Err(e)) => {
                eprintln!("  [fill-watch] Start({groups:?}) failed: {e}");
                self.groups.truncate(before);
                vec![]
            }
            Err(_) => {
                println!("  [fill-watch] Start({groups:?}) timed out after {APP_CALL_TIMEOUT:?}");
                vec![]
            }
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let groups = std::mem::take(&mut self.groups);
        if groups.is_empty() {
            return;
        }
        println!("  [fill-watch] ending the subscription to groups {groups:?}");
        let proxy = self.proxy.clone();
        self.rt.spawn(async move {
            let _ = proxy.end(groups).await;
        });
    }
}

use zbus::{zvariant, Connection};

use super::layout::dbusmenu_item_to_menuitem;
use crate::app_call::{bounded, bounded_or_late, Late, TimedOut, APP_CALL_TIMEOUT};
use super::{DbusmenuLayout, DbusmenuProxy};
use crate::model::MenuResponse;

/// Fetch full menu tree from a dbusmenu source (depth -1 = everything).
///
/// With `prime`, first sends AboutToShow and "opened" to each top-level
/// submenu so lazily built menus fill in (done on focus). Without it, only
/// reads the current tree (done when a frame menu opens): priming again
/// there would make apps such as Electron rebuild their layout, emit
/// LayoutUpdated, and have the extension rebuild the bar under the open
/// menu.
///
/// Every call into the app is bounded (S1-9): Late when one is not
/// answered in time, so the menu counts as missing, with that call still
/// in flight (S1-10).
pub(crate) async fn fetch_dbusmenu_toplevel(
    conn: &Connection,
    sender: &str,
    object_path: &str,
    prime: bool,
) -> Result<MenuResponse, Late> {
    // The proxy owns its names, so a call can outlive the read.
    let proxy: DbusmenuProxy<'static> = match DbusmenuProxy::builder(conn)
        .destination(sender.to_owned())
        .expect("valid destination")
        .path(object_path.to_owned())
        .expect("valid path")
        .build()
        .await
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("  [dbusmenu] proxy failed: {}", e);
            return Ok(MenuResponse::empty());
        }
    };

    if prime {
        prime_toplevel(&proxy).await?;
    }

    // Full tree now that submenus are populated
    let p = proxy.clone();
    let layout = match bounded_or_late(async move { p.get_layout(0, -1, vec![]).await }).await? {
        Ok((_rev, layout)) => layout,
        Err(e) => {
            eprintln!("  [dbusmenu] GetLayout (full) failed: {}", e);
            return Ok(MenuResponse::empty());
        }
    };

    let (_root_id, _root_props, children) = &layout;
    let mut items = Vec::new();

    for child_val in children {
        if let Ok(child) = <DbusmenuLayout as TryFrom<_>>::try_from(child_val.clone()) {
            if let Some(mi) = dbusmenu_item_to_menuitem(&child) {
                items.push(mi);
            }
        }
    }

    Ok(MenuResponse::of(items))
}

/// AboutToShow and "opened" on the root and each top-level submenu, to
/// trigger lazy population. Each call is bounded.
async fn prime_toplevel(proxy: &DbusmenuProxy<'static>) -> Result<(), Late> {
    let p = proxy.clone();
    let _ = bounded_or_late(async move { p.about_to_show(0).await }).await?;

    // First pass: depth 1 to discover top-level items
    let p = proxy.clone();
    let layout = match bounded_or_late(async move { p.get_layout(0, 1, vec![]).await }).await? {
        Ok((_rev, layout)) => layout,
        Err(e) => {
            eprintln!("  [dbusmenu] GetLayout failed: {}", e);
            return Ok(());
        }
    };

    // Call AboutToShow + Event('opened') on each top-level submenu to trigger lazy population
    let (_root_id, _root_props, children) = &layout;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);
    for child_val in children {
        if let Ok(child) = <DbusmenuLayout as TryFrom<_>>::try_from(child_val.clone()) {
            let id = child.0;
            let p = proxy.clone();
            let _ = bounded_or_late(async move { p.about_to_show(id).await }).await?;
            let p = proxy.clone();
            let opened = async move { p.event(id, "opened", zvariant::Value::I32(0), timestamp).await };
            let _ = bounded_or_late(opened).await?;
        }
    }
    Ok(())
}

/// Fetch children of a dbusmenu submenu (fresh, with AboutToShow).
pub(crate) async fn fetch_dbusmenu_submenu(conn: &Connection, sender: &str, object_path: &str, parent_id: i32) -> MenuResponse {
    let proxy = match DbusmenuProxy::builder(conn)
        .destination(sender)
        .expect("valid destination")
        .path(object_path)
        .expect("valid path")
        .build()
        .await
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("  [dbusmenu] proxy failed: {}", e);
            return MenuResponse::empty();
        }
    };

    // Bounded (S1-9): a busy app's submenu opens empty rather than late.
    let Ok(layout) = submenu_layout(&proxy, parent_id).await else {
        println!("  [dbusmenu] submenu {} timed out after {:?}", parent_id, APP_CALL_TIMEOUT);
        return MenuResponse::empty();
    };
    let Some(layout) = layout else {
        return MenuResponse::empty();
    };

    let (_id, _props, children) = &layout;
    let mut items = Vec::new();

    for child_val in children {
        if let Ok(child) = <DbusmenuLayout as TryFrom<_>>::try_from(child_val.clone()) {
            if let Some(mi) = dbusmenu_item_to_menuitem(&child) {
                items.push(mi);
            }
        }
    }

    MenuResponse::of(items)
}

/// AboutToShow and "opened" on `parent_id` (both are needed for apps like
/// Electron to fill it in), then its layout at depth 1. Each call is
/// bounded; Ok(None) when the layout cannot be read.
async fn submenu_layout(proxy: &DbusmenuProxy<'_>, parent_id: i32) -> Result<Option<DbusmenuLayout>, TimedOut> {
    let _ = bounded(proxy.about_to_show(parent_id)).await?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);
    let _ = bounded(proxy.event(parent_id, "opened", zvariant::Value::I32(0), timestamp)).await?;
    match bounded(proxy.get_layout(parent_id, 1, vec![])).await? {
        Ok((_rev, layout)) => Ok(Some(layout)),
        Err(e) => {
            eprintln!("  [dbusmenu] GetLayout({}) failed: {}", parent_id, e);
            Ok(None)
        }
    }
}

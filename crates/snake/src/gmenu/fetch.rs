use std::collections::HashMap;
use zbus::{zvariant, Connection};

use super::actions_state::{fetch_action_states, ActionInfo, ActionStates};
use super::target::Target;
use crate::app_call::{bounded, APP_CALL_TIMEOUT};
use super::{Groups, GtkMenusProxy};
use crate::model::{strip_mnemonic, MenuItem, MenuResponse};

/// Convert a single GMenuModel item dict to a MenuItem. A submenu with no
/// `label` (the gtk4-menus module's untitled menu, gtk4-inject-r2 F1) gets
/// an empty one, so the frame places it as untitled; a leaf with no label
/// has nothing to show and is dropped.
pub(crate) fn gmenu_item_to_menuitem(item: &HashMap<String, zvariant::OwnedValue>, action_states: &ActionStates) -> Option<MenuItem> {
    let label = item
        .get("label")
        .and_then(|v| <String as TryFrom<_>>::try_from(v.clone()).ok())
        .map(|l| strip_mnemonic(&l));

    let action = item
        .get("action")
        .and_then(|v| <String as TryFrom<_>>::try_from(v.clone()).ok())
        .unwrap_or_default();

    let submenu = item
        .get(":submenu")
        .and_then(|v| <(u32, u32) as TryFrom<_>>::try_from(v.clone()).ok());

    let label = match (label, submenu) {
        (Some(label), _) => label,
        (None, Some(_)) => String::new(),
        (None, None) => return None,
    };

    let accel = item
        .get("accel")
        .and_then(|v| <String as TryFrom<_>>::try_from(v.clone()).ok())
        .unwrap_or_default();

    if let Some((sub_group, _sub_index)) = submenu {
        Some(MenuItem {
            fallback_keys: String::new(),
            accel_display: String::new(),
            id: format!("g:{}", sub_group),
            label,
            item_type: "submenu".into(),
            enabled: true,
            action,
            submenu_id: format!("g:{}", sub_group),
            children: vec![],
            accel: String::new(),
            url: String::new(),
            exec: String::new(),
            toggle_type: String::new(),
            toggle_state: None,
            builtin: String::new(),
        })
    } else {
        let info = action_states.get(&action);
        let mut enabled = if action.is_empty() {
            true
        } else {
            info.map(|i| i.enabled).unwrap_or(true)
        };
        let mut toggle_type = info.map(|i| i.toggle_type.clone()).unwrap_or_default();
        let mut toggle_state = info.and_then(|i| i.toggle_state);

        // Leaf ids carry the g: prefix that routes ActivateItem to the
        // GMenuModel path; an item without an action has no id, as before.
        // An item with a target carries it in its id with its type
        // (`g:win.mode::basic`, `g:win.zoom(int32 2)`), so each radio of
        // one action has an id of its own and is activated with its target
        // as the value the app gave (P2-5, RB-6).
        let mut action = action;
        let id = match (action.is_empty(), item.get("target")) {
            (true, _) => String::new(),
            (false, None) => format!("g:{}", action),
            (false, Some(target)) => match Target::of(target) {
                Some(t) => {
                    (toggle_type, toggle_state) = target_toggle(info, target);
                    // As GTK's menu tracker shows it: insensitive when the
                    // target is not of the action's parameter type (none,
                    // for an action without one) or the action is not
                    // exported. Unknown (no states read) stays enabled.
                    if info.is_some_and(|i| i.param != t.sig) || action_states.lacks(&action) {
                        enabled = false;
                    }
                    format!("g:{}", t.detailed(&action))
                }
                // A target snake cannot pass on (a container type): the
                // item is shown, disabled, and cannot be run.
                None => {
                    action.clear();
                    enabled = false;
                    (toggle_type, toggle_state) = (String::new(), None);
                    String::new()
                }
            },
        };
        Some(MenuItem {
            fallback_keys: String::new(),
            accel_display: String::new(),
            id,
            label,
            item_type: "item".into(),
            enabled,
            action,
            submenu_id: String::new(),
            children: vec![],
            accel,
            url: String::new(),
            exec: String::new(),
            toggle_type,
            toggle_state,
            builtin: String::new(),
        })
    }
}

/// The toggle of an item with a target, as GTK's menus decide it (and
/// `actions::value::toggle` for `x:` items): a radio, on when the action's
/// state equals the target (a state of another type never does); none for
/// a stateless action or one snake could not describe.
fn target_toggle(info: Option<&ActionInfo>, target: &zvariant::OwnedValue) -> (String, Option<bool>) {
    match info.and_then(|i| i.state.as_ref()) {
        Some(state) => ("radio".to_string(), Some(state == target)),
        None => (String::new(), None),
    }
}

/// Fetch children of a GMenuModel submenu group.
pub(crate) async fn fetch_gmenu_submenu(
    conn: &Connection,
    bus_name: &str,
    menubar_path: &str,
    group_id: u32,
    app_actions_path: &str,
    win_actions_path: &str,
) -> MenuResponse {
    let proxy = match GtkMenusProxy::builder(conn)
        .destination(bus_name)
        .expect("valid destination")
        .path(menubar_path)
        .expect("valid path")
        .build()
        .await
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("  [gmenu] proxy failed: {}", e);
            return MenuResponse::empty();
        }
    };

    let mut items = Vec::new();
    let groups_to_end = vec![group_id];

    // Bounded (S1-9): a busy app's submenu opens empty rather than late.
    let groups = match bounded(proxy.start(vec![group_id])).await {
        Ok(Ok(g)) => g,
        Ok(Err(e)) => {
            eprintln!("  [gmenu] Start({}) failed: {}", group_id, e);
            return MenuResponse::empty();
        }
        Err(_) => {
            println!("  [gmenu] Start({}) timed out after {:?}", group_id, APP_CALL_TIMEOUT);
            let _ = proxy.end(groups_to_end).await;
            return MenuResponse::empty();
        }
    };

    // Process starting from (group_id, 0), following :section links
    fn collect_submenu_items(
        groups: &Groups,
        target_group: u32,
        target_menu: u32,
        items: &mut Vec<MenuItem>,
        is_first_section: &mut bool,
        action_states: &ActionStates,
    ) {
        for (g, m, menu_items) in groups {
            if *g != target_group || *m != target_menu {
                continue;
            }
            for item in menu_items {
                if item.contains_key(":section") {
                    if let Some(section_val) = item.get(":section") {
                        if let Ok((sg, si)) =
                            <(u32, u32) as TryFrom<_>>::try_from(section_val.clone())
                        {
                            // Add separator between sections (unless it's the first)
                            if !*is_first_section && !items.is_empty() {
                                items.push(MenuItem {
                                    fallback_keys: String::new(),
                                    accel_display: String::new(),
                                    id: String::new(),
                                    label: String::new(),
                                    item_type: "separator".into(),
                                    enabled: false,
                                    action: String::new(),
                                    submenu_id: String::new(),
                                    children: vec![],
                                    accel: String::new(),
                                    url: String::new(),
                                    exec: String::new(),
                                    toggle_type: String::new(),
                                    toggle_state: None,
                                    builtin: String::new(),
                                });
                            }
                            *is_first_section = false;
                            collect_submenu_items(groups, sg, si, items, is_first_section, action_states);
                        }
                    }
                    continue;
                }
                if let Some(mi) = gmenu_item_to_menuitem(item, action_states) {
                    items.push(mi);
                }
            }
        }
    }

    // Fetch action states for this submenu's items
    let action_states = fetch_action_states(conn, bus_name, app_actions_path, win_actions_path).await;

    let mut is_first = true;
    collect_submenu_items(&groups, group_id, 0, &mut items, &mut is_first, &action_states);

    let _ = proxy.end(groups_to_end).await;

    MenuResponse::of(items)
}

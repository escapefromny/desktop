use super::accel::parse_dbusmenu_shortcut;
use super::DbusmenuLayout;
use crate::model::{strip_mnemonic, MenuItem};

/// Convert a dbusmenu layout node to a MenuItem, recursively including children.
pub(crate) fn dbusmenu_item_to_menuitem(layout: &DbusmenuLayout) -> Option<MenuItem> {
    let (id, props, children) = layout;

    // Filter out invisible items (default is true per dbusmenu spec)
    let visible = props
        .get("visible")
        .and_then(|v| <bool as TryFrom<_>>::try_from(v.clone()).ok())
        .unwrap_or(true);
    if !visible {
        return None;
    }

    let label = props
        .get("label")
        .and_then(|v| <String as TryFrom<_>>::try_from(v.clone()).ok())
        .map(|l| strip_mnemonic(&l))
        .unwrap_or_default();

    let item_type_str = props
        .get("type")
        .and_then(|v| <String as TryFrom<_>>::try_from(v.clone()).ok())
        .unwrap_or_default();

    let enabled = props
        .get("enabled")
        .and_then(|v| <bool as TryFrom<_>>::try_from(v.clone()).ok())
        .unwrap_or(true);

    let has_submenu = props
        .get("children-display")
        .and_then(|v| <String as TryFrom<_>>::try_from(v.clone()).ok())
        .map(|v| v == "submenu")
        .unwrap_or(false);

    let toggle_type_str = props
        .get("toggle-type")
        .and_then(|v| <String as TryFrom<_>>::try_from(v.clone()).ok())
        .unwrap_or_default();

    let toggle_type = match toggle_type_str.as_str() {
        "checkmark" => "checkmark".to_string(),
        "radio" => "radio".to_string(),
        _ => String::new(),
    };

    let toggle_state = if toggle_type.is_empty() {
        None
    } else {
        Some(props
            .get("toggle-state")
            .and_then(|v| <i32 as TryFrom<_>>::try_from(v.clone()).ok())
            .map(|v| v == 1)
            .unwrap_or(false))
    };

    if item_type_str == "separator" {
        return Some(MenuItem {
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

    if label.is_empty() {
        return None;
    }

    // Recursively convert children
    let mut child_items = Vec::new();
    for child_val in children {
        if let Ok(child) = <DbusmenuLayout as TryFrom<_>>::try_from(child_val.clone()) {
            if let Some(mi) = dbusmenu_item_to_menuitem(&child) {
                child_items.push(mi);
            }
        }
    }

    if has_submenu || !child_items.is_empty() {
        Some(MenuItem {
            fallback_keys: String::new(),
            accel_display: String::new(),
            id: format!("d:{}", id),
            label,
            item_type: "submenu".into(),
            enabled,
            action: String::new(),
            submenu_id: format!("d:{}", id),
            children: child_items,
            accel: String::new(),
            url: String::new(),
            exec: String::new(),
            toggle_type: String::new(),
            toggle_state: None,
            builtin: String::new(),
        })
    } else {
        let accel = parse_dbusmenu_shortcut(props);
        Some(MenuItem {
            fallback_keys: String::new(),
            accel_display: String::new(),
            id: format!("d:{}", id),
            label,
            item_type: "item".into(),
            enabled,
            action: id.to_string(),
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

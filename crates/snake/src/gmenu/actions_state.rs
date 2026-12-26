use std::collections::HashMap;

use futures_lite::future;
use zbus::{zvariant, Connection};

use crate::app_call::{within, APP_CALL_TIMEOUT};

/// DescribeAll for building a menu: bounded by APP_CALL_TIMEOUT (S1-2), so
/// a group that does not answer in time counts as missing and its items
/// fall back to their next source (normally the keystroke). None on a
/// timeout as on any failure.
pub(crate) async fn describe_all_bounded(
    conn: &Connection,
    bus_name: &str,
    path: &str,
) -> Option<HashMap<String, ActionDesc>> {
    within(APP_CALL_TIMEOUT, describe_all(conn, bus_name, path))
        .await
        .unwrap_or_else(|| {
            println!("  [actions] DescribeAll on {} timed out after {:?}", path, APP_CALL_TIMEOUT);
            None
        })
}

// ---------------------------------------------------------------------------
// org.gtk.Actions.DescribeAll
// ---------------------------------------------------------------------------

/// One action as DescribeAll gives it: enabled, the type of its parameter
/// ("" for none) and its state, if it is stateful.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ActionDesc {
    pub(crate) enabled: bool,
    pub(crate) param: String,
    pub(crate) state: Option<zvariant::OwnedValue>,
}

/// The actions of the group at `path`, by their names within the group
/// (`quit`, not `app.quit`). None when the call or its reply fails.
pub(crate) async fn describe_all(
    conn: &Connection,
    bus_name: &str,
    path: &str,
) -> Option<HashMap<String, ActionDesc>> {
    // Use raw call_method — DescribeAll returns a{s(bgav)} and the `g`
    // (signature) type doesn't map cleanly to the proxy macro's String.
    let reply = conn
        .call_method(Some(bus_name), path, Some("org.gtk.Actions"), "DescribeAll", &())
        .await
        .map_err(|e| println!("  [actions] DescribeAll on {} failed: {}", path, e))
        .ok()?;

    // DescribeAll returns a{s(bgav)}.  Deserialize with exact types.
    type Raw = (bool, zvariant::Signature, Vec<zvariant::OwnedValue>);
    let dict: HashMap<String, Raw> = reply
        .body()
        .deserialize()
        .map_err(|e| println!("  [actions] deserialize failed: {}", e))
        .ok()?;
    Some(
        dict.into_iter()
            .map(|(name, (enabled, sig, state))| {
                let desc = ActionDesc {
                    enabled,
                    param: sig.to_string(),
                    state: state.into_iter().next(),
                };
                (name, desc)
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Action states for GMenuModel items
// ---------------------------------------------------------------------------

/// Info about a single action from DescribeAll.
#[derive(Clone, Debug)]
pub(crate) struct ActionInfo {
    pub(crate) enabled: bool,
    /// The type of its parameter ("" for none), which an item's target
    /// must have (RB-6).
    pub(crate) param: String,
    pub(crate) toggle_type: String,   // "" | "checkmark" | "radio"
    pub(crate) toggle_state: Option<bool>,
    /// The action's state as the app gave it, for items with a target.
    pub(crate) state: Option<zvariant::OwnedValue>,
}

/// The actions of a GMenuModel app's groups, by scoped name (`win.mode`).
#[derive(Clone, Debug, Default)]
pub(crate) struct ActionStates {
    pub(crate) actions: HashMap<String, ActionInfo>,
    /// The scopes (`app`, `win`) whose DescribeAll answered. Any other
    /// scope (`unity`) is never described, so its actions stay unknown.
    pub(crate) described: Vec<&'static str>,
}

impl ActionStates {
    pub(crate) fn get(&self, action: &str) -> Option<&ActionInfo> {
        self.actions.get(action)
    }

    /// Whether `action` is known not to be exported: its scope's group was
    /// described and does not have it. Unknown (no states read, or the
    /// group did not answer) is not "not exported".
    pub(crate) fn lacks(&self, action: &str) -> bool {
        !self.actions.contains_key(action)
            && action.split_once('.').is_some_and(|(scope, _)| self.described.contains(&scope))
    }
}

/// Fetch action info (enabled + toggle state) from the app and window
/// action groups, both asked at once, each bounded (S1-2). Never the menus
/// object path: GTK serves only org.gtk.Menus there (F3).
pub(crate) async fn fetch_action_states(
    conn: &Connection,
    bus_name: &str,
    app_actions_path: &str,
    win_actions_path: &str,
) -> ActionStates {
    let mut states = ActionStates::default();
    let describe = |path: &str| {
        let path = path.to_string();
        async move {
            if path.is_empty() {
                return None;
            }
            describe_all_bounded(conn, bus_name, &path).await
        }
    };
    let (app, win) = future::zip(describe(app_actions_path), describe(win_actions_path)).await;
    for (namespace, dict) in [("app", app), ("win", win)] {
        if dict.is_some() {
            states.described.push(namespace);
        }
        for (action_name, desc) in dict.into_iter().flatten() {
            states.actions.insert(format!("{}.{}", namespace, action_name), info(&desc));
        }
    }

    println!("  [actions] {} action states fetched", states.actions.len());
    states
}

/// Toggle type from the state value, for an item without a target, as
/// GMenuModel items have always had it: a boolean state is a checkmark, a
/// string state a radio (on when non-empty). An item with a target
/// compares the state with it instead (`fetch::target_toggle`).
fn info(desc: &ActionDesc) -> ActionInfo {
    let (toggle_type, toggle_state) = match &desc.state {
        None => (String::new(), None),
        Some(state) => {
            if let Ok(b) = <bool>::try_from(state.clone()) {
                ("checkmark".to_string(), Some(b))
            } else if let Ok(s) = <String>::try_from(state.clone()) {
                ("radio".to_string(), Some(!s.is_empty()))
            } else {
                (String::new(), None)
            }
        }
    };
    ActionInfo {
        enabled: desc.enabled,
        param: desc.param.clone(),
        toggle_type,
        toggle_state,
        state: desc.state.clone(),
    }
}

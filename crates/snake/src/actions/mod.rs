//! Exported GTK actions (`Source::GtkAction`, id prefix `x:`): the app's
//! and window's org.gtk.Actions groups, read with DescribeAll once per menu
//! open for enabled and toggle state, activated with Activate, and the
//! standard app menu built from their names (resolution step 5).

pub(crate) mod activate;
pub(crate) mod avail;
pub(crate) mod standard;
pub(crate) mod value;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use zbus::Connection;

use futures_lite::future;

use crate::gmenu::{describe_all_bounded, ActionDesc};

/// Where the focused app's exported actions live, from FocusChanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ActionPaths {
    pub(crate) bus_name: String,
    /// The `app.` group's object path ("" when the app has none).
    pub(crate) app_path: String,
    /// The `win.` group's object path ("" when the window has none).
    pub(crate) win_path: String,
}

impl ActionPaths {
    /// The paths FocusChanged gave, or None when there is nothing to call.
    pub(crate) fn from_focus(bus_name: &str, app_path: &str, win_path: &str) -> Option<Self> {
        if bus_name.is_empty() || (app_path.is_empty() && win_path.is_empty()) {
            return None;
        }
        Some(ActionPaths {
            bus_name: bus_name.into(),
            app_path: app_path.into(),
            win_path: win_path.into(),
        })
    }

    /// The group path and the name within it of a scoped action name
    /// (`app.quit` → (app path, `quit`)). Only `app.` and `win.` are
    /// exported groups.
    pub(crate) fn locate<'a>(&'a self, action: &'a str) -> Option<(&'a str, &'a str)> {
        let (scope, name) = action.split_once('.')?;
        let path = match scope {
            "app" => &self.app_path,
            "win" => &self.win_path,
            _ => return None,
        };
        (!path.is_empty() && !name.is_empty()).then_some((path.as_str(), name))
    }
}

/// The exported actions by scoped name (`app.quit`, `win.undo`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ActionTable(pub(crate) HashMap<String, ActionDesc>);

impl ActionTable {
    /// DescribeAll on the app's and the window's action groups, both at
    /// once and each bounded (S1-2); a group that cannot be read in time
    /// contributes nothing, so its items fall back to their keystrokes.
    pub(crate) async fn fetch(conn: &Connection, paths: &ActionPaths) -> Self {
        let describe = |path: &str| {
            let path = path.to_string();
            async move {
                if path.is_empty() {
                    return None;
                }
                describe_all_bounded(conn, &paths.bus_name, &path).await
            }
        };
        let (app, win) = future::zip(describe(&paths.app_path), describe(&paths.win_path)).await;
        let mut table = HashMap::new();
        for (scope, group) in [("app", app), ("win", win)] {
            table.extend(group.into_iter().flatten().map(|(name, desc)| (format!("{scope}.{name}"), desc)));
        }
        ActionTable(table)
    }

    pub(crate) fn get(&self, name: &str) -> Option<&ActionDesc> {
        self.0.get(name)
    }
}

/// A detailed action name as `x:` ids carry it: `app.quit`, or
/// `win.mode::dark` for an action with a target. The syntax is GTK-like,
/// not GTK's: in GTK, `name::target` always means a string target (typed
/// targets are written `name(gvariant)`), while here the text after `::`
/// is read as the action's own parameter type (`win.zoom::5` passes the
/// int32 5 to an `i` action; see `value::parse_target`). Action names
/// cannot contain ':', so the first `::` splits. None when the name is
/// not a valid scoped action name.
pub(crate) fn split_detailed(detailed: &str) -> Option<(&str, Option<&str>)> {
    let (name, target) = match detailed.split_once("::") {
        Some((name, target)) => (name, Some(target)),
        None => (detailed, None),
    };
    (action_name_is_valid(name) && name.contains('.')).then_some((name, target))
}

/// An action name as GLib's `g_action_name_is_valid` takes it (ASCII
/// letters, digits, '-' and '.', not empty), and, stricter than GLib, with
/// no leading, trailing or doubled '.', so that the scope and every part of
/// the name are non-empty.
pub(crate) fn action_name_is_valid(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && name.split('.').all(|part| !part.is_empty())
}

/// The detailed name of an action with an optional target.
pub(crate) fn detailed(name: &str, target: Option<&str>) -> String {
    match target {
        Some(t) => format!("{name}::{t}"),
        None => name.into(),
    }
}

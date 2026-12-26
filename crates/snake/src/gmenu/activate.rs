use std::collections::HashMap;
use zbus::{zvariant, Connection};

use super::target::{split, Target};
use super::{describe_all_bounded, GtkActionsProxy};
use crate::resolve::dump::escape;

/// Invoke a GMenuModel action: `app.foo`, or `win.mode::basic` or
/// `win.zoom(int32 2)` for an item with a target, which is passed as the
/// action's parameter.
///
/// `app.` and `win.` actions run on their groups' paths, a target typed
/// by the group's DescribeAll (RB-6). `unity.` actions run on the menubar
/// path (RB2-4): only an appmenu-gtk-module menubar has `unity.*` items,
/// and it serves their org.gtk.Actions on that path. Snake never
/// describes the menus path (F3), so a `unity.*` target is passed as the
/// value the item gave it, its own GVariant type, unchecked: as GTK passes
/// a menu item's target, and never coerced. Any other group has no path.
///
/// The action name and every error are the app's text, so each is
/// escaped in the log (`{:?}`, `escape`; RB-4, RB2-9).
pub(crate) async fn activate_gmenu_action(
    conn: &Connection,
    bus_name: &str,
    paths: ActionPaths<'_>,
    action: &str,
) {
    // An item without a target is activated by its name as it always was;
    // only a target needs the action's parameter type.
    let (action, target) = match split(action) {
        Some(split) => split,
        None if !action.contains("::") && !action.ends_with(')') => (action, None),
        None => {
            eprintln!("  [gmenu] malformed action: {:?}", action);
            return;
        }
    };
    // Parse action namespace: "app.foo" → ("app", "foo")
    let (namespace, action_name) = match action.split_once('.') {
        Some((ns, name)) => (ns, name),
        None => {
            eprintln!("  [gmenu] malformed action: {:?}", action);
            return;
        }
    };

    let target_path = match namespace {
        "app" => paths.app,
        "win" => paths.win,
        "unity" => paths.menubar,
        _ => {
            eprintln!("  [gmenu] unknown action namespace: {:?}", namespace);
            return;
        }
    };

    if target_path.is_empty() {
        eprintln!("  [gmenu] no actions path for namespace {:?}", namespace);
        return;
    }

    let param = match (target, namespace) {
        (None, _) => None,
        (Some(target), "unity") => match target.value() {
            Some(value) => Some(value),
            None => {
                eprintln!("  [gmenu] {:?} refused: {:?} is not a value of type {:?}", action, target.text, target.sig);
                return;
            }
        },
        (Some(target), _) => match target_parameter(conn, bus_name, target_path, action_name, &target).await {
            Ok(param) => param,
            Err(e) => {
                eprintln!("  [gmenu] {:?} refused: {}", action, escape(&e));
                return;
            }
        },
    };
    if let Err(e) = activate_on(conn, bus_name, target_path, action_name, param).await {
        eprintln!("  [gmenu] Activate({:?}) failed: {}", action, escape(&e.to_string()));
    }
}

/// The object paths of a GMenuModel source's action groups.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ActionPaths<'a> {
    pub(crate) app: &'a str,
    pub(crate) win: &'a str,
    /// The menus path: activation only, for `unity.*` (RB2-4).
    pub(crate) menubar: &'a str,
}

/// The parameter for `target`: its value, as the type the item gave it,
/// when the action at `path` takes that type now (bounded, S1-2). An
/// error says why the call is refused: the action is not there, takes no
/// parameter, or takes another type (a string '2' is never sent as an
/// int32 2, RB-6).
async fn target_parameter(
    conn: &Connection,
    bus_name: &str,
    path: &str,
    name: &str,
    target: &Target,
) -> Result<Option<zvariant::OwnedValue>, String> {
    let group = describe_all_bounded(conn, bus_name, path)
        .await
        .ok_or_else(|| format!("cannot describe the actions at {path}"))?;
    let desc = group.get(name).ok_or_else(|| format!("{name} is not exported"))?;
    if desc.param.is_empty() {
        return Err(format!("{name} takes no parameter"));
    }
    if desc.param != target.sig {
        return Err(format!("{:?} of type {:?} is not a parameter of type {:?}", target.text, target.sig, desc.param));
    }
    target.value().map(Some).ok_or_else(|| format!("{:?} is not a value of type {:?}", target.text, target.sig))
}

/// Calls org.gtk.Actions.Activate for the action `name` of the group at
/// `path`, with its parameter if it takes one. The platform data is empty:
/// snake has no startup or activation token to pass on.
pub(crate) async fn activate_on(
    conn: &Connection,
    bus_name: &str,
    path: &str,
    name: &str,
    parameter: Option<zvariant::OwnedValue>,
) -> zbus::Result<()> {
    let proxy = GtkActionsProxy::builder(conn)
        .destination(bus_name)?
        .path(path)?
        .build()
        .await?;
    proxy.activate(name, parameter.into_iter().collect(), HashMap::new()).await
}

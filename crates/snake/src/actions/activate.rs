//! Running an `x:` item: org.gtk.Actions.Activate on the app's or the
//! window's action group, with the item's target as the action's
//! parameter.

use zbus::zvariant::OwnedValue;
use zbus::Connection;

use super::value::parameter;
use super::{split_detailed, ActionPaths, ActionTable};
use crate::gmenu::{activate_on, describe_all};

/// What to call for a detailed action name, checked against the app's
/// actions as they are now: the group path, the name within it and the
/// parameter. An error says why the call is refused.
pub(crate) fn plan<'a>(
    paths: &'a ActionPaths,
    detailed: &'a str,
    table: &ActionTable,
) -> Result<(&'a str, &'a str, Option<OwnedValue>), String> {
    let (name, target) = split_detailed(detailed).ok_or_else(|| format!("malformed action {detailed:?}"))?;
    let (path, local) = paths.locate(name).ok_or_else(|| format!("{name} is not in an exported group"))?;
    let desc = table.get(name).ok_or_else(|| format!("{name} is not exported"))?;
    if !desc.enabled {
        return Err(format!("{name} is disabled"));
    }
    let param = parameter(desc, target).ok_or_else(|| match (target, desc.param.as_str()) {
        (None, sig) => format!("{name} needs a parameter of type {sig}"),
        (Some(t), "") => format!("{name} takes no parameter, got {t:?}"),
        (Some(t), sig) => format!("{t:?} is not a {sig} for {name}"),
    })?;
    Ok((path, local, param))
}

/// Activates `detailed` (`app.quit`, `win.mode::dark`). The action's group
/// is described first, so a name the app does not export, a disabled
/// action or a target that does not fit is refused without a call.
pub(crate) async fn activate_exported(conn: &Connection, paths: &ActionPaths, detailed: &str) -> Result<(), String> {
    let (name, _) = split_detailed(detailed).ok_or_else(|| format!("malformed action {detailed:?}"))?;
    let (path, scope) = match paths.locate(name) {
        Some((path, _)) => (path, name.split_once('.').map_or("", |(s, _)| s)),
        None => return Err(format!("{name} is not in an exported group")),
    };
    let group = describe_all(conn, &paths.bus_name, path)
        .await
        .ok_or_else(|| format!("cannot describe the actions at {path}"))?;
    let table = ActionTable(group.into_iter().map(|(n, d)| (format!("{scope}.{n}"), d)).collect());
    let (path, local, param) = plan(paths, detailed, &table)?;
    activate_on(conn, &paths.bus_name, path, local, param)
        .await
        .map_err(|e| format!("Activate({name}) failed: {e}"))
}

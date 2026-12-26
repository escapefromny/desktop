//! The whole first level of an exported GMenuModel: the top-level menus
//! with their own items, so the frame can tell each menu's role from the
//! actions inside. Nested submenus stay lazy (`g:<group>`).

use std::collections::{BTreeSet, HashMap};
use zbus::{zvariant, Connection};

use super::actions_state::{fetch_action_states, ActionStates};
use crate::app_call::{bounded_or_late, Late};
use super::fetch::gmenu_item_to_menuitem;
use super::marker::Marker;
use super::{Groups, GtkMenusProxy};
use crate::model::MenuItem;

/// How many rounds of Start the walk makes for sections that live in
/// groups not yet fetched. Real menus need one or two.
const MAX_ROUNDS: usize = 4;

/// The top-level menus of the GMenuModel at `menubar_path`, each with its
/// items (sections separated) and its marks (`marker`). With `with_states`, items carry the live
/// enabled and toggle state of their actions. Ok(None) when the menu cannot
/// be read; Late when a Start is not answered within the app-call bound
/// (S1-9), so the menu counts as missing, with that Start still in flight
/// (S1-10).
pub(crate) async fn fetch_gmenu_tree(
    conn: &Connection,
    bus_name: &str,
    menubar_path: &str,
    app_actions_path: &str,
    win_actions_path: &str,
    with_states: bool,
) -> Result<Option<Vec<(MenuItem, Marker)>>, Late> {
    let Some(proxy) = proxy(conn, bus_name, menubar_path).await else {
        return Ok(None);
    };

    let mut started: BTreeSet<u32> = BTreeSet::new();
    let mut groups: Groups = vec![];
    let mut want: BTreeSet<u32> = BTreeSet::from([0]);
    let mut top: Vec<Top> = vec![];
    let mut menus: Vec<MenuItem> = vec![];

    for _ in 0..MAX_ROUNDS {
        let fresh: Vec<u32> = want.difference(&started).copied().collect();
        if !fresh.is_empty() {
            started.extend(fresh.iter().copied());
            let start = {
                let (proxy, fresh) = (proxy.clone(), fresh.clone());
                async move { proxy.start(fresh).await }
            };
            match bounded_or_late(start).await {
                Ok(Ok(g)) => groups.extend(g),
                Ok(Err(e)) => eprintln!("  [gmenu] Start({:?}) failed: {}", fresh, e),
                Err(late) => {
                    // The app gets the Start late; End follows it there.
                    // Snake still hears the late reply, so it can tell the
                    // extension when the app answers (S1-10).
                    let _ = proxy.end(started.into_iter().collect()).await;
                    return Err(late);
                }
            }
        }
        want.clear();

        (top, menus) = level(&groups, &mut want);
        for (g, _) in top.iter().filter_map(|(_, sub, _)| *sub) {
            if !started.contains(&g) {
                want.insert(g);
            }
        }
        if want.is_subset(&started) {
            break;
        }
    }

    if with_states {
        let states = fetch_action_states(conn, bus_name, app_actions_path, win_actions_path).await;
        for (menu, (_, sub, _)) in menus.iter_mut().zip(&top) {
            if let Some((g, m)) = sub {
                menu.children.clear();
                let mut first = true;
                collect(&groups, *g, *m, &mut menu.children, &mut first, &states, &mut BTreeSet::new());
            }
        }
    }

    let _ = proxy.end(started.into_iter().collect()).await;
    if groups.is_empty() {
        return Ok(None);
    }
    Ok(Some(menus.into_iter().zip(top).map(|(menu, (_, _, marker))| (menu, marker)).collect()))
}

/// A top-level item: the item, the (group, menu) of its submenu, its marks.
type Top = (MenuItem, Option<(u32, u32)>, Marker);

/// The top level of the menubar in `groups` (from group 0) with each
/// top-level menu's own items, as `fetch_gmenu_tree` reads it on focus,
/// so `resolve::exported::has_items` can judge any Start's reply as it
/// judges that read.
pub(crate) fn first_level(groups: &Groups) -> Vec<MenuItem> {
    level(groups, &mut BTreeSet::new()).1
}

/// The top-level items of `groups`, and the same as menus with their own
/// items; the groups missing for them are added to `want`.
fn level(groups: &Groups, want: &mut BTreeSet<u32>) -> (Vec<Top>, Vec<MenuItem>) {
    let mut top = vec![];
    collect_top(groups, 0, 0, &mut top, want);
    let states = ActionStates::default();
    let menus = top
        .iter()
        .map(|(mi, sub, _)| {
            let mut mi = mi.clone();
            if let Some((g, m)) = sub {
                collect(groups, *g, *m, &mut mi.children, &mut true, &states, want);
            }
            mi
        })
        .collect();
    (top, menus)
}

/// A proxy that owns its names, so a Start can outlive the read (S1-10).
async fn proxy(conn: &Connection, bus_name: &str, menubar_path: &str) -> Option<GtkMenusProxy<'static>> {
    GtkMenusProxy::builder(conn)
        .destination(bus_name.to_owned())
        .ok()?
        .path(menubar_path.to_owned())
        .ok()?
        .build()
        .await
        .map_err(|e| eprintln!("  [gmenu] proxy failed: {}", e))
        .ok()
}

/// The top-level items of menu (g, m), following sections, each with the
/// (group, menu) of its submenu and its marks.
fn collect_top(groups: &Groups, g: u32, m: u32, out: &mut Vec<Top>, want: &mut BTreeSet<u32>) {
    let Some(items) = find(groups, g, m) else {
        want.insert(g);
        return;
    };
    for item in items {
        if let Some((sg, sm)) = pair(item, ":section") {
            collect_top(groups, sg, sm, out, want);
            continue;
        }
        if let Some(mi) = gmenu_item_to_menuitem(item, &ActionStates::default()) {
            out.push((mi, pair(item, ":submenu"), Marker::of(item)));
        }
    }
}

/// The items of menu (g, m), a separator between sections, as the nested
/// OpenSubmenu does. Groups not fetched yet are added to `want`.
fn collect(
    groups: &Groups,
    g: u32,
    m: u32,
    out: &mut Vec<MenuItem>,
    first: &mut bool,
    states: &ActionStates,
    want: &mut BTreeSet<u32>,
) {
    let Some(items) = find(groups, g, m) else {
        want.insert(g);
        return;
    };
    for item in items {
        if let Some((sg, sm)) = pair(item, ":section") {
            if !*first && !out.is_empty() {
                out.push(MenuItem {
                    item_type: "separator".into(),
                    ..MenuItem::default()
                });
            }
            *first = false;
            collect(groups, sg, sm, out, first, states, want);
            continue;
        }
        if let Some(mi) = gmenu_item_to_menuitem(item, states) {
            out.push(mi);
        }
    }
}

fn find(groups: &Groups, g: u32, m: u32) -> Option<&Vec<HashMap<String, zvariant::OwnedValue>>> {
    groups.iter().find(|(gg, mm, _)| *gg == g && *mm == m).map(|(_, _, items)| items)
}

fn pair(item: &HashMap<String, zvariant::OwnedValue>, key: &str) -> Option<(u32, u32)> {
    item.get(key)
        .and_then(|v| <(u32, u32) as TryFrom<_>>::try_from(v.clone()).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::wire::Origin;
    use crate::resolve::exported::has_items;
    use zvariant::{OwnedValue, Value};

    fn ov<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
        OwnedValue::try_from(v.into()).unwrap()
    }

    fn item(label: &str) -> HashMap<String, OwnedValue> {
        HashMap::from([("label".into(), ov(label)), ("action".into(), ov("app.frob"))])
    }

    fn link(key: &str, label: &str, group: u32, menu: u32) -> HashMap<String, OwnedValue> {
        let mut e = HashMap::from([(key.to_string(), ov((group, menu)))]);
        if !label.is_empty() {
            e.insert("label".into(), ov(label));
        }
        e
    }

    fn labels(menus: &[MenuItem]) -> Vec<(String, Vec<String>)> {
        menus.iter().map(|m| (m.label.clone(), m.children.iter().map(|c| c.label.clone()).collect())).collect()
    }

    #[test]
    fn the_first_level_follows_sections_and_the_menus_own_items() {
        let groups: Groups = vec![
            (0, 0, vec![link(":section", "", 0, 1)]),
            (0, 1, vec![link(":submenu", "_File", 1, 0), item("About")]),
            (1, 0, vec![link(":section", "", 1, 1)]),
            (1, 1, vec![item("Open"), link(":submenu", "Recent", 2, 0)]),
        ];
        let menus = first_level(&groups);
        assert_eq!(labels(&menus), [("File".into(), vec!["Open".into(), "Recent".into()]), ("About".into(), vec![])]);
        assert!(has_items(&menus, Origin::GMenu));
    }

    #[test]
    fn a_menu_whose_group_is_missing_reads_as_empty() {
        // Only group 0 answered (a linked Start refused or late).
        let groups: Groups = vec![(0, 0, vec![link(":submenu", "_File", 1, 0)])];
        let menus = first_level(&groups);
        assert_eq!(labels(&menus), [("File".into(), vec![])]);
        assert!(!has_items(&menus, Origin::GMenu));
        assert!(first_level(&vec![]).is_empty(), "no reply at all");
    }
}

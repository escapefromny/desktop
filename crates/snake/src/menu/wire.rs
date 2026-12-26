//! Between the internal model and the JSON the extension reads.
//!
//! `from_wire` adapts what today's fetchers produce (GMenuModel, dbusmenu
//! and curated configs, all as `MenuItem`) into `Item`s with sources.
//! `to_wire` renders an `Item` once its source is chosen: the id prefix
//! says which source runs it (`g:`, `d:`, `x:`, `a:`, `n:`), and keystroke,
//! url and exec items carry only those fields, as today.
//!
//! The wire `accel` is both the accelerator shown and, for an item with
//! no id, url or exec, the keystroke the extension sends (design R2-1).
//! So an item run by its keystroke shows that keystroke; any other item
//! shows only its own accelerator (`Item::accel`: the app's exported menu,
//! its harvested `.ui` or shortcuts dialog, its GTK3 key binding, or a
//! curated menu), never a keystroke it keeps only as a fallback source.

use super::avail::{choose, Availability};
use super::{Item, Kind, Source, Toggle};
use crate::actions::detailed;
use crate::atspi::is_widget_scoped;
use crate::gmenu::{split_target, Target};
use crate::model::MenuItem;

/// Which fetcher a `MenuItem` came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Origin {
    GMenu,
    Dbusmenu,
    Curated,
}

impl Origin {
    fn name(self) -> &'static str {
        match self {
            Origin::GMenu => "gmenu",
            Origin::Dbusmenu => "dbusmenu",
            Origin::Curated => "curated",
        }
    }
}

pub(crate) fn from_wire(mi: &MenuItem, origin: Origin) -> Item {
    let mut item = match mi.item_type.as_str() {
        "separator" => return Item::separator().with_provenance(origin.name()),
        "submenu" => {
            let children = mi.children.iter().map(|c| from_wire(c, origin)).collect();
            let mut sub = Item::submenu(&mi.label, children);
            sub.submenu_id = mi.submenu_id.clone();
            sub
        }
        _ => {
            let mut leaf = Item::item(&mi.label);
            leaf.sources = leaf_sources(mi, origin);
            leaf.toggle = match (mi.toggle_type.as_str(), mi.toggle_state) {
                ("checkmark", state) => Some(Toggle::Check(state.unwrap_or(false))),
                ("radio", state) => Some(Toggle::Radio(state.unwrap_or(false))),
                _ => None,
            };
            leaf
        }
    };
    item.accel = mi.accel.clone();
    item.enabled = mi.enabled;
    item.provenance = origin.name().into();
    item
}

fn leaf_sources(mi: &MenuItem, origin: Origin) -> Vec<Source> {
    let mut sources = vec![];
    match origin {
        Origin::GMenu if !mi.action.is_empty() => sources.push(Source::GMenu {
            action: mi.action.clone(),
            target: gmenu_target(mi),
        }),
        Origin::Dbusmenu => {
            if let Some(id) = mi.id.strip_prefix("d:").and_then(|s| s.parse().ok()) {
                sources.push(Source::Dbusmenu { id });
            }
        }
        _ => {}
    }
    // Curated items: the extension has always preferred url, then exec,
    // then the keystroke; keep that order.
    if origin == Origin::Curated {
        if !mi.url.is_empty() {
            sources.push(Source::Url(mi.url.clone()));
        }
        if !mi.exec.is_empty() {
            sources.push(Source::Exec(mi.exec.clone()));
        }
        if !mi.accel.is_empty() {
            sources.push(Source::Keys {
                accel: mi.accel.clone(),
            });
        }
    }
    sources
}

/// The target a GMenuModel item's id carries, with its type
/// (`g:win.mode::basic`, `g:win.zoom(int32 2)`, see `gmenu::target`), when
/// the id names the item's own action.
fn gmenu_target(mi: &MenuItem) -> Option<Target> {
    let (name, target) = split_target(mi.id.strip_prefix("g:")?)?;
    (name == mi.action).then_some(target)?
}

pub(crate) fn to_wire(item: &Item, avail: &dyn Availability) -> MenuItem {
    match &item.kind {
        Kind::Separator => MenuItem {
            item_type: "separator".into(),
            ..MenuItem::default()
        },
        Kind::Builtin(name) => MenuItem {
            label: item.label.clone(),
            item_type: "builtin".into(),
            enabled: true,
            builtin: name.clone(),
            ..MenuItem::default()
        },
        Kind::Submenu => MenuItem {
            id: item.submenu_id.clone(),
            label: item.label.clone(),
            item_type: "submenu".into(),
            enabled: item.enabled,
            submenu_id: item.submenu_id.clone(),
            children: item.children.iter().map(|c| to_wire(c, avail)).collect(),
            ..MenuItem::default()
        },
        Kind::Item => leaf_to_wire(item, avail),
    }
}

fn leaf_to_wire(item: &Item, avail: &dyn Availability) -> MenuItem {
    let (source, enabled) = choose(item, avail);
    let mut mi = MenuItem {
        label: item.label.clone(),
        item_type: "item".into(),
        enabled,
        accel: item.accel.clone(),
        ..MenuItem::default()
    };
    if let Some(toggle) = avail.toggle(item, source) {
        let (kind, on) = match toggle {
            Toggle::Check(on) => ("checkmark", on),
            Toggle::Radio(on) => ("radio", on),
        };
        mi.toggle_type = kind.into();
        mi.toggle_state = Some(on);
    }
    match source {
        // A target goes in the id with its type (`g:win.mode::basic`,
        // `g:win.zoom(int32 2)`); every radio of one action is so offered
        // under an id of its own.
        Some(Source::GMenu { action, target }) => {
            let id = target.as_ref().map_or_else(|| action.clone(), |t| t.detailed(action));
            daemon_side(&mut mi, "g:", &id, action)
        }
        Some(Source::Dbusmenu { id }) => daemon_side(&mut mi, "d:", &id.to_string(), &id.to_string()),
        // The id carries the target in a GTK-like detailed name
        // (`x:win.mode::dark`); `action` stays the bare name.
        Some(Source::GtkAction { name, target }) => {
            daemon_side(&mut mi, "x:", &detailed(name, target.as_deref()), name)
        }
        Some(Source::AtspiAction { name }) => {
            daemon_side(&mut mi, "a:", name, name);
            // A widget-scoped action that cannot be sent to the focused
            // widget at activation runs as the item's keystroke (A1-11).
            // Sent only after the action failed: it is not shown.
            if is_widget_scoped(name) {
                mi.fallback_keys = item.keystroke().unwrap_or_default().into();
            }
        }
        Some(Source::Gtk3Node { path }) => daemon_side(&mut mi, "n:", path, path),
        // A keystroke item carries only its accel; the extension sends it.
        // The shown accel is the keystroke itself, so the two cannot differ
        // (plan X1 rule 3: a conventional key is shown only here).
        Some(Source::Keys { accel }) => mi.accel = accel.clone(),
        Some(Source::Url(url)) => mi.url = url.clone(),
        Some(Source::Exec(exec)) => mi.exec = exec.clone(),
        None => {}
    }
    mi
}

fn daemon_side(mi: &mut MenuItem, prefix: &str, key: &str, action: &str) {
    mi.id = format!("{prefix}{key}");
    mi.action = action.into();
}

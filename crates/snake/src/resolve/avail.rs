//! Availability for every source kind at once, as read when a frame menu
//! opens: exported actions (`actions::avail::Live`), the window's AT-SPI
//! action list (A1) and the GTK3 menu read (G1).

use std::collections::BTreeSet;

use crate::actions::avail::Live;
use crate::atspi::is_widget_scoped;
use crate::menu::avail::{Avail, Availability};
use crate::menu::{Item, Source, Toggle};

/// What one menu open knows.
#[derive(Debug, Default)]
pub(crate) struct Sources {
    /// The exported action groups' DescribeAll.
    pub(crate) live: Live,
    /// The window's AT-SPI actions now (presence = enabled, F2), or None
    /// when they could not be read: AT-SPI off, no frame for the window,
    /// or no answer within the bound.
    pub(crate) atspi: Option<BTreeSet<String>>,
    /// Whether the GTK3 menus were read for this open, so each item's
    /// `enabled` is current.
    pub(crate) gtk3: bool,
}

impl Availability for Sources {
    fn check(&self, item: &Item, source: &Source) -> Avail {
        match source {
            Source::AtspiAction { name } => atspi(self.atspi.as_ref(), name),
            Source::Gtk3Node { path } if !path.is_empty() && self.gtk3 => {
                if item.enabled {
                    Avail::Enabled
                } else {
                    Avail::Disabled
                }
            }
            Source::Gtk3Node { .. } => Avail::Missing,
            _ => self.live.check(item, source),
        }
    }

    fn toggle(&self, item: &Item, source: Option<&Source>) -> Option<Toggle> {
        self.live.toggle(item, source)
    }
}

/// An AT-SPI action is enabled when the window lists it. An absent one is
/// disabled (design.md L1-4: every AT-SPI source names an action known to
/// the app: its own `.ui`, its shortcuts dialog, a curated menu, or the
/// live list itself), except a widget-scoped one (`clipboard.paste`,
/// `text.undo`): those are listed only on the focused widget's chain, so
/// absence says where the focus is, not that the command cannot run, and
/// the item's keystroke, which GTK delivers to the focused widget, is
/// tried next. With no list, the source is missing, and so it is with an
/// empty one (M1b-4): a window that lists no GAction at all (a GTK3 window,
/// whose frame lists none; a GTK4 window always lists its `window.*`
/// actions) cannot run any AT-SPI action source, so absence there says
/// nothing about the command, and the item's next source is tried.
fn atspi(list: Option<&BTreeSet<String>>, name: &str) -> Avail {
    match list {
        None => Avail::Missing,
        Some(list) if list.is_empty() => Avail::Missing,
        Some(list) if list.contains(name) => Avail::Enabled,
        Some(_) if is_widget_scoped(name) => Avail::Missing,
        Some(_) => Avail::Disabled,
    }
}

/// Whether any item under `items` has a source of the kind `wanted` picks.
pub(crate) fn uses(items: &[Item], wanted: &impl Fn(&Source) -> bool) -> bool {
    items.iter().any(|i| i.sources.iter().any(wanted) || uses(&i.children, wanted))
}

pub(crate) fn is_atspi(source: &Source) -> bool {
    matches!(source, Source::AtspiAction { .. })
}

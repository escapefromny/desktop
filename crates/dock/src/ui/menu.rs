//! A tile's right-click menu. It is one of [`efnyui::menu`]'s, as the menu
//! bar's are, over the tile's icon; the host says what is in it
//! ([`crate::model::menu`] makes its rows) and does what is chosen.
//!
//! Its popup covers the monitor, see-through, so that flyouts have room.
use efnyui::menu::column::Metrics;
use efnyui::menu::host::{Host, Menus};
use efnyui::menu::rows::Source;
use efnyui::menu::track::{Title, Track};
use efnyui::menu::view::{self, MenuView};
use efnyui::{geometry, style};
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, Pixels, Task, Window, WindowHandle, point,
    popup::*, px,
};

use crate::geometry::rect;
use crate::link::Outbox;
use crate::model::menu::{self, Say};
use crate::protocol::{MenuEntry, ProgramMessage, Screen};

/// Between a menu and the icon it is over.
const APART: f32 = 8.0;
/// Between a menu and the edges of the screen.
const EDGE: f32 = 8.0;

/// How the desktop has its menus.
#[derive(Clone, Debug)]
pub struct Looks {
    pub font: String,
    pub animate: bool,
}

/// Where a menu goes.
#[derive(Clone, Copy, Debug)]
pub struct Over {
    /// The icon, in the dock's window.
    pub icon: Bounds<Pixels>,
    pub dock_height: f64,
    pub screen: Screen,
}

impl Over {
    /// The icon on the monitor, whose bottom is the dock window's.
    fn icon(&self) -> geometry::Rect {
        let i = self.icon;
        let down = (self.screen.height - self.dock_height) as f32;
        geometry::rect(
            i.origin.x.into(),
            f32::from(i.origin.y) + down,
            i.size.width.into(),
            i.size.height.into(),
        )
    }

    /// Where its menu and flyouts may be: over the icon, and under the bar.
    fn room(&self) -> geometry::Rect {
        let top = self.screen.work[1] as f32 + EDGE;
        let bottom = self.icon().y - APART;
        geometry::rect(
            EDGE,
            top,
            self.screen.width as f32 - 2.0 * EDGE,
            (bottom - top).max(0.0),
        )
    }
}

/// The menu of the tile `key`: there for as long as it is.
#[derive(Debug)]
pub struct TileMenu {
    pub menus: Menus<Say>,
    key: String,
    outbox: Outbox,
}

impl Host for TileMenu {
    type Act = Say;

    fn menus(&self) -> &Menus<Say> {
        &self.menus
    }

    fn menus_mut(&mut self) -> &mut Menus<Say> {
        &mut self.menus
    }

    fn perform(&mut self, act: &Say, _: &mut Context<Self>) {
        self.outbox.send(&ProgramMessage::Command {
            key: self.key.clone(),
            command: act.0.clone(),
        });
    }
}

impl TileMenu {
    pub fn new(
        key: String,
        entries: &[MenuEntry],
        over: Over,
        looks: Looks,
        window: &Window,
        outbox: Outbox,
    ) -> TileMenu {
        let font = gpui::font(looks.font);
        let ruler = |size| style::ruler(window.text_system().clone(), font.clone(), size);
        let mut track = Track::new(Metrics {
            label: ruler(style::MENU_SIZE),
            keys: ruler(style::KEYS_SIZE),
            room: over.room(),
        });
        track.above = true;
        track.titles = vec![Title {
            label: String::new(),
            art: (),
            rect: over.icon(),
            source: Source::Rows(menu::rows(entries)),
        }];
        track.show(0);
        TileMenu {
            menus: Menus::new(track, font, looks.animate),
            key,
            outbox,
        }
    }
}

/// Opens the popup for `menu` over the dock window `parent`.
pub fn open(
    menu: Entity<TileMenu>,
    over: Over,
    parent: AnyWindowHandle,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MenuView<TileMenu>>>> {
    let screen = over.screen;
    let options = PopupOptions {
        parent,
        // Up and right from the dock window's bottom left corner, which is
        // the monitor's.
        anchor_rect: rect(0.0, 0.0, screen.width, over.dock_height),
        anchor: PopupAnchor::BottomLeft,
        gravity: PopupGravity::TopRight,
        constraint_adjustment: PopupConstraintAdjustment::empty(),
        offset: point(px(0.), px(0.)),
        grab: true,
    };
    let size = (screen.width as f32, screen.height as f32);
    view::open(menu, size, 0.0, options, cx)
}

/// Tells the menu that its popup `window` is up; the menu.
pub fn opened(window: WindowHandle<MenuView<TileMenu>>, cx: &mut App) -> Option<Entity<TileMenu>> {
    let view = window.entity(cx).ok()?;
    let menu = view.read(cx).host().clone();
    menu.update(cx, |menu, cx| menu.opened(window, &view, cx));
    Some(menu)
}

//! The tile the pointer carries: a see-through popup over the whole monitor
//! that takes no clicks, as the icon goes where the dock's own window does
//! not reach. The button stays held on the dock's window, which hears every
//! move and says where the icon is.
use efnyui::theme::Theme;
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Pixels, Task, WeakEntity, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowKind,
    WindowOptions, div, point, popup::*, prelude::*, px,
};

use super::dock_view::DockView;
use super::paint;
use crate::art::Picture;
use crate::geometry::magnify::LABEL_OFFSET;
use crate::geometry::rect;
use crate::model::carry::Carried;
use crate::protocol::Screen;
use crate::stack::glass::Glass;

/// What letting go would do.
const REMOVE: &str = "Remove";

/// `c`'s icon in a window whose top is `dy` above the dock window's.
pub fn icon(c: &Carried, dy: f64) -> Option<(Bounds<Pixels>, Picture)> {
    let at = rect(
        c.at.0 - c.side / 2.0,
        c.at.1 + dy - c.side / 2.0,
        c.side,
        c.side,
    );
    Some((at, c.icon.clone()?))
}

pub struct CarryView {
    carried: Carried,
    /// From the monitor's top to the dock window's.
    dy: f64,
    /// Told once this is on screen, so the dock stops drawing the icon.
    dock: WeakEntity<DockView>,
    placed: bool,
}

impl CarryView {
    pub fn follow(&mut self, carried: Carried, cx: &mut Context<Self>) {
        self.carried = carried;
        cx.notify();
    }
}

impl Render for CarryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let glass = Glass::of(&Theme::get(cx));
        if !self.placed {
            self.placed = true;
            window.set_input_region(Some(&[]));
            let dock = self.dock.clone();
            window.on_next_frame(move |_, cx| {
                let _ = dock.update(cx, |d, cx| d.carry_shown(cx));
            });
            cx.notify();
        }
        let c = &self.carried;
        let bottom = c.at.1 + self.dy - c.side / 2.0 - LABEL_OFFSET;
        div()
            .size_full()
            .children(icon(c, self.dy).map(|i| paint::icons(vec![i], glass)))
            .children(
                c.removes
                    .then(|| paint::label(REMOVE.into(), c.at.0, bottom, &glass)),
            )
    }
}

/// Opens it over the dock window `parent`, `height` tall, for `carried`.
pub fn open(
    carried: Carried,
    screen: Screen,
    parent: AnyWindowHandle,
    height: f64,
    dock: WeakEntity<DockView>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<CarryView>>> {
    let options = WindowOptions {
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(rect(
            0.0,
            0.0,
            screen.width,
            screen.height,
        ))),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        focus: false,
        kind: WindowKind::AnchoredPopup(PopupOptions {
            parent,
            // Up and right from the monitor's bottom left corner.
            anchor_rect: rect(0.0, 0.0, screen.width, height),
            anchor: PopupAnchor::BottomLeft,
            gravity: PopupGravity::TopRight,
            constraint_adjustment: PopupConstraintAdjustment::empty(),
            offset: point(px(0.), px(0.)),
            // A grab would take the pointer from the dock's window.
            grab: false,
        }),
        ..Default::default()
    };
    cx.open_window(options, move |_, cx| {
        cx.new(|_| CarryView {
            carried,
            dy: screen.height - height,
            dock,
            placed: false,
        })
    })
}

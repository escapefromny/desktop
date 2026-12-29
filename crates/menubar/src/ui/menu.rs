//! The menus' popup under the bar, as wide as the bar.
use efnyui::geometry::rect;
use efnyui::menu::host::Host;
use efnyui::menu::view::{self, bounds};
use gpui::{point, popup::*, px, Context, Window};

use super::bar::Bar;
use super::style::BAR;
use crate::log;

/// Opens the popup, `wide` by `tall`, below the bar in `window`.
pub fn open((wide, tall): (f32, f32), window: &mut Window, cx: &mut Context<Bar>) {
    let options = PopupOptions {
        parent: window.window_handle(),
        anchor_rect: bounds(rect(0.0, 0.0, wide, BAR)),
        anchor: PopupAnchor::BottomLeft,
        gravity: PopupGravity::BottomRight,
        constraint_adjustment: PopupConstraintAdjustment::empty(),
        offset: point(px(0.), px(0.)),
        grab: true,
    };
    let popup = view::open(cx.entity(), (wide, tall), BAR, options, cx);
    cx.spawn(async move |bar, cx| {
        let opened = match popup.await {
            Ok(popup) => popup.entity(cx).and_then(|view| bar.update(cx, |bar, cx| bar.opened(popup, &view, cx))),
            Err(e) => Err(e),
        };
        if let Err(e) = opened {
            log::line(format_args!("could not open the menus' window: {e}"));
            let _ = bar.update(cx, |bar, cx| {
                bar.menus.track.close();
                cx.notify();
            });
        }
    })
    .detach();
}

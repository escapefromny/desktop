//! Paints the dock's [`Frame`].
use gpui::{Bounds, Corners, Pixels, Styled, canvas, fill, px, rgba};

use crate::geometry::magnify::DOT;
use crate::model::frame::Frame;

pub fn frame(f: Frame) -> impl gpui::IntoElement + Styled {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let at = |r: Bounds<Pixels>| Bounds::new(r.origin + b.origin, r.size);
            if let Some(back) = f.back {
                let back = fill(at(back), rgba(0x2828_288C))
                    .corner_radii(px(16.))
                    .border_widths(px(1.))
                    .border_color(rgba(0xFFFF_FF1F));
                window.paint_quad(back);
            }
            for r in f.dots {
                window.paint_quad(fill(at(r), rgba(0xFFFF_FFD9)).corner_radii(px(DOT as f32 / 2.)));
            }
            for r in f.separators {
                window.paint_quad(fill(at(r), rgba(0xFFFF_FF4D)));
            }
            for (r, image) in f.icons {
                let _ = window.paint_image(at(r), at(r), Corners::default(), image, 0, false);
            }
        },
    )
    .absolute()
    .size_full()
}

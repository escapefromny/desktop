//! Paints the dock's [`Frame`].
use gpui::{
    Bounds, Corners, IntoElement, ParentElement, Pixels, SharedString, Styled, canvas, div, fill,
    px, rgba,
};

use crate::art::Picture;
use crate::geometry::magnify::DOT;
use crate::model::frame::Frame;

pub fn frame(f: Frame) -> impl IntoElement + Styled {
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

pub fn icons(icons: Vec<(Bounds<Pixels>, Picture)>) -> impl IntoElement + Styled {
    frame(Frame {
        icons,
        ..Frame::default()
    })
}

/// A name in its bubble, centred at `x`, its bottom at `y`.
pub fn label(text: String, x: f64, y: f64) -> impl IntoElement {
    // A wide centred box, so the label needs no measuring.
    let wide = 1000.0;
    div()
        .absolute()
        .left(px((x - wide / 2.0) as f32))
        .top(px(y as f32 - 26.))
        .w(px(wide as f32))
        .flex()
        .justify_center()
        .child(
            div()
                .px(px(10.))
                .py(px(4.))
                .rounded(px(6.))
                .bg(rgba(0x1E1E_1EE6))
                .text_color(gpui::white())
                .text_size(px(13.))
                .line_height(px(18.))
                .whitespace_nowrap()
                .child(SharedString::from(text)),
        )
}

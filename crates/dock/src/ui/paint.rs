//! Paints the dock's [`Frame`].
use gpui::{
    Bounds, Corners, IntoElement, ParentElement, Pixels, SharedString, Styled, canvas, div, fill,
    px,
};

use crate::art::Picture;
use crate::geometry::magnify::DOT;
use crate::model::frame::Frame;
use crate::stack::glass::Glass;

pub fn frame(f: Frame, glass: Glass) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let at = |r: Bounds<Pixels>| Bounds::new(r.origin + b.origin, r.size);
            if let Some(back) = f.back {
                let back = fill(at(back), glass.dock)
                    .corner_radii(px(16.))
                    .border_widths(px(1.))
                    .border_color(glass.dock_edge);
                window.paint_quad(back);
            }
            for r in f.dots {
                window.paint_quad(fill(at(r), glass.dot).corner_radii(px(DOT as f32 / 2.)));
            }
            for r in f.separators {
                window.paint_quad(fill(at(r), glass.separator));
            }
            for (r, image) in f.icons {
                let _ = window.paint_image(at(r), at(r), Corners::default(), image, 0, false);
            }
        },
    )
    .absolute()
    .size_full()
}

pub fn icons(icons: Vec<(Bounds<Pixels>, Picture)>, glass: Glass) -> impl IntoElement + Styled {
    frame(
        Frame {
            icons,
            ..Frame::default()
        },
        glass,
    )
}

/// A name in its bubble, centred at `x`, its bottom at `y`.
pub fn label(text: String, x: f64, y: f64, glass: &Glass) -> impl IntoElement {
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
                .bg(glass.bubble)
                .text_color(glass.text)
                .text_size(px(13.))
                .line_height(px(18.))
                .whitespace_nowrap()
                .child(SharedString::from(text)),
        )
}

//! Paints a stack view's [`Op`]s into a window.
use gpui::{
    App, Bounds, ContentMask, Corners, PathBuilder, Pixels, Point, ScaledPixels, SharedString,
    Styled, TransformationMatrix, Window, canvas, fill, point, px, radians, size,
};

use crate::log;
use crate::stack::ops::{Op, Outline, Turn};

fn path(o: &Outline, stroke: Option<f64>) -> Option<gpui::Path> {
    let p = |x: f64, y: f64| point(px(x as f32), px(y as f32));
    let mut b = stroke.map_or_else(PathBuilder::fill, |w| PathBuilder::stroke(px(w as f32)));
    let r = o.radius.max(0.1);
    let (l, t, right, bottom) = (o.x, o.y, o.x + o.width, o.y + o.height);
    let corner = |b: &mut PathBuilder, x, y| b.arc_to(p(r, r), px(0.), false, true, p(x, y));
    b.move_to(p(l + r, t));
    b.line_to(p(right - r, t));
    corner(&mut b, right, t + r);
    b.line_to(p(right, bottom - r));
    corner(&mut b, right - r, bottom);
    let (tip, half, depth) = o.tip;
    b.line_to(p(tip + half, bottom));
    b.line_to(p(tip, bottom + depth));
    b.line_to(p(tip - half, bottom));
    b.line_to(p(l + r, bottom));
    corner(&mut b, l, bottom - r);
    b.line_to(p(l, t + r));
    corner(&mut b, l + r, t);
    b.close();
    b.build().ok()
}

fn svg(
    window: &mut Window,
    cx: &App,
    at: Bounds<Pixels>,
    key: String,
    svg: &str,
    color: gpui::Rgba,
    turn: Turn,
) {
    // Drawn round a whole pixel and moved by the matrix, so its parts never
    // shift against each other.
    let sf = window.scale_factor();
    let dev = |v: (f64, f64)| -> Point<ScaledPixels> {
        point(px(v.0 as f32).scale(sf), px(v.1 as f32).scale(sf))
    };
    let s = f64::from(sf);
    let whole = (
        (turn.centre.0 * s).round() / s,
        (turn.centre.1 * s).round() / s,
    );
    let matrix = TransformationMatrix::unit()
        .translate(dev(turn.centre))
        .rotate(radians(turn.degrees.to_radians() as f32))
        .translate(dev(turn.pivot))
        .scale(size(turn.scale as f32, turn.scale as f32))
        .translate(dev((-turn.pivot.0, -turn.pivot.1)))
        .translate(dev((-whole.0, -whole.1)));
    // Clear pixels all round, or a turned edge is jagged and picks up its
    // neighbours in the atlas.
    let (w, h) = (f32::from(at.size.width), f32::from(at.size.height));
    let natural = svg
        .split_once("width=\"")
        .and_then(|(_, v)| v.split_once('"')?.0.parse::<f32>().ok())
        .filter(|n| *n > 0.0)
        .unwrap_or(w.max(1.0));
    let framed = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}"><g transform="translate(2 2) scale({})">{svg}</g></svg>"#,
        w + 4.0,
        h + 4.0,
        w / natural,
    );
    let origin = at.origin + point(px(whole.0 as f32 - 2.0), px(whole.1 as f32 - 2.0));
    let at = Bounds::new(origin, size(px(w + 4.0), px(h + 4.0)));
    let key = SharedString::from(key);
    if let Err(e) = window.paint_svg(at, key, Some(framed.as_bytes()), matrix, color.into(), cx) {
        log::once("paint svg", format_args!("could not draw a picture: {e}"));
    }
}

pub fn paint(op: Op, window: &mut Window, cx: &App) {
    match op {
        Op::Image(at, image) => {
            let _ = window.paint_image(at, at, Corners::default(), image, 0, false);
        }
        Op::Svg {
            at,
            key,
            svg: s,
            color,
            turn,
        } => svg(window, cx, at, key, &s, color, turn),
        Op::Box(at, radius, color) => {
            window.paint_quad(fill(at, color).corner_radii(px(radius as f32)))
        }
        Op::Panel(outline, stroke, color) => {
            if let Some(path) = path(&outline, stroke) {
                window.paint_path(path, color);
            }
        }
        Op::Clip(bounds, ops) => window.with_content_mask(Some(ContentMask { bounds }), |window| {
            ops.into_iter().for_each(|op| paint(op, window, cx));
        }),
    }
}

/// The whole window, painted with `ops`.
pub fn layer(ops: Vec<Op>) -> impl gpui::IntoElement + Styled {
    canvas(
        |_, _, _| (),
        move |_, _, window, cx| ops.into_iter().for_each(|op| paint(op, window, cx)),
    )
    .absolute()
    .size_full()
}

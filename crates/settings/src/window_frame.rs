//! Client-side window frame for Linux/Wayland desktops: shadow, rounded
//! corners, and invisible resize grips along free edges.

use gpui::{
    AnyElement, Bounds, BoxShadow, Corners, CursorStyle, Decorations, Div, Edges, Hsla,
    IntoElement, MouseButton, ParentElement, Pixels, ResizeEdge, Size, Stateful, Styled, Tiling,
    Window, div, point, prelude::*, px, size,
};

/// Rounds to whole physical screen pixels so fractional scale factors do not
/// introduce 1-pixel seams.
pub fn whole_pixels(length: Pixels, scale: f32) -> Pixels {
    (length * scale - px(0.5)).ceil() / scale
}

/// Room for the drop shadow around the window.
const MARGIN: Pixels = px(40.0);

/// How far outside the window edge the resize grip extends.
const GRIP: Pixels = px(10.0);

/// How far along an edge a corner resize grip reaches.
const CORNER_REACH: Pixels = px(20.0);

/// Corner radius for free window corners (matches libadwaita's 12px window radius).
pub const RADIUS: Pixels = px(12.0);

const EDGES: [ResizeEdge; 8] = [
    ResizeEdge::Top,
    ResizeEdge::Bottom,
    ResizeEdge::Left,
    ResizeEdge::Right,
    // Corners last so they take precedence over sides where they overlap.
    ResizeEdge::TopLeft,
    ResizeEdge::TopRight,
    ResizeEdge::BottomLeft,
    ResizeEdge::BottomRight,
];

/// Describes which window edges are drawn client-side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowFrame {
    /// `None` when the compositor draws server-side decorations.
    tiling: Option<Tiling>,
    /// Margin of a free edge, rounded to whole physical pixels.
    margin: Pixels,
}

impl WindowFrame {
    pub fn of(window: &Window) -> Self {
        let tiling = match window.window_decorations() {
            Decorations::Server => None,
            Decorations::Client { tiling } => Some(tiling),
        };
        let margin = whole_pixels(MARGIN, window.scale_factor());
        Self { tiling, margin }
    }

    /// Space between the Wayland surface and the visible window body.
    pub fn margins(&self) -> Edges<Pixels> {
        let margin = |tiled: bool| if tiled { px(0.0) } else { self.margin };
        self.tiling.map_or(Edges::default(), |tiling| Edges {
            top: margin(tiling.top),
            right: margin(tiling.right),
            bottom: margin(tiling.bottom),
            left: margin(tiling.left),
        })
    }

    /// Corner radii: rounded only where both adjacent edges are untiled.
    pub fn corners(&self) -> Corners<Pixels> {
        let radius = |tiled: bool| if tiled { px(0.0) } else { RADIUS };
        self.tiling.map_or(Corners::default(), |tiling| Corners {
            top_left: radius(tiling.top || tiling.left),
            top_right: radius(tiling.top || tiling.right),
            bottom_right: radius(tiling.bottom || tiling.right),
            bottom_left: radius(tiling.bottom || tiling.left),
        })
    }

    /// Total surface size needed to yield a visible window of `window` size.
    pub fn surface_for(window: Size<Pixels>) -> Size<Pixels> {
        if cfg!(target_os = "macos") {
            window
        } else {
            size(window.width + MARGIN * 2.0, window.height + MARGIN * 2.0)
        }
    }

    /// Visible window size inside a surface of `surface` size.
    pub fn inner_size(&self, surface: Size<Pixels>) -> Size<Pixels> {
        let margins = self.margins();
        size(
            surface.width - margins.left - margins.right,
            surface.height - margins.top - margins.bottom,
        )
    }

    /// Interactive input region (window body + resize grips, excluding outer shadow).
    fn input_region(&self, surface: Size<Pixels>) -> Bounds<Pixels> {
        let margins = self.margins();
        let unused = |margin: Pixels| (margin - GRIP).max(px(0.0));
        Bounds::from_corners(
            point(unused(margins.left), unused(margins.top)),
            point(
                surface.width - unused(margins.right),
                surface.height - unused(margins.bottom),
            ),
        )
    }

    fn can_resize(&self, edge: ResizeEdge) -> bool {
        let Some(tiling) = self.tiling else {
            return false;
        };
        match edge {
            ResizeEdge::Top => !tiling.top,
            ResizeEdge::Bottom => !tiling.bottom,
            ResizeEdge::Left => !tiling.left,
            ResizeEdge::Right => !tiling.right,
            ResizeEdge::TopLeft => !tiling.top && !tiling.left,
            ResizeEdge::TopRight => !tiling.top && !tiling.right,
            ResizeEdge::BottomLeft => !tiling.bottom && !tiling.left,
            ResizeEdge::BottomRight => !tiling.bottom && !tiling.right,
        }
    }

    /// Wraps `contents` with CSD shadow, rounded corners, and edge resize grips.
    pub fn wrap(&self, contents: Div, border: Hsla, window: &mut Window) -> AnyElement {
        if self.tiling.is_none() {
            return contents.into_any_element();
        }
        window.set_client_inset(MARGIN);
        let corners = self.corners();
        window.set_client_corner_radii(corners);
        let region = self.input_region(window.viewport_size());
        window.set_input_region(Some(&[region]));

        let active = window.is_window_active();
        let margins = self.margins();
        let grips = EDGES
            .into_iter()
            .filter(|&edge| self.can_resize(edge))
            .map(|edge| grip(edge, margins));
        let contents = contents
            .rounded_tl(corners.top_left)
            .rounded_tr(corners.top_right)
            .rounded_br(corners.bottom_right)
            .rounded_bl(corners.bottom_left)
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .shadow(shadow(active))
            .occlude();
        div()
            .relative()
            .size_full()
            .pt(margins.top)
            .pr(margins.right)
            .pb(margins.bottom)
            .pl(margins.left)
            .children(grips)
            .child(contents)
            .into_any_element()
    }
}

fn shadow(active: bool) -> Vec<BoxShadow> {
    let strength = if active { 1.0 } else { 0.55 };
    let layer = |down: f32, blur: f32, spread: f32, alpha: f32| {
        let color = Hsla {
            a: alpha * strength,
            ..gpui::black()
        };
        BoxShadow::new(px(0.0), px(down), color)
            .blur_radius(px(blur))
            .spread_radius(px(spread))
    };
    vec![
        layer(0.0, 0.0, 1.0, 0.22),
        layer(2.0, 4.0, 0.0, 0.20),
        layer(8.0, 10.0, 0.0, 0.34),
    ]
}

fn grip(edge: ResizeEdge, margins: Edges<Pixels>) -> Stateful<Div> {
    let (name, cursor) = match edge {
        ResizeEdge::Top => ("grip-top", CursorStyle::ResizeUpDown),
        ResizeEdge::Bottom => ("grip-bottom", CursorStyle::ResizeUpDown),
        ResizeEdge::Left => ("grip-left", CursorStyle::ResizeLeftRight),
        ResizeEdge::Right => ("grip-right", CursorStyle::ResizeLeftRight),
        ResizeEdge::TopLeft => ("grip-top-left", CursorStyle::ResizeUpLeftDownRight),
        ResizeEdge::BottomRight => ("grip-bottom-right", CursorStyle::ResizeUpLeftDownRight),
        ResizeEdge::TopRight => ("grip-top-right", CursorStyle::ResizeUpRightDownLeft),
        ResizeEdge::BottomLeft => ("grip-bottom-left", CursorStyle::ResizeUpRightDownLeft),
    };
    let outer = |margin: Pixels| margin - GRIP;
    let reach = GRIP + CORNER_REACH;
    let strip = div().id(name).absolute().cursor(cursor).on_mouse_down(
        MouseButton::Left,
        move |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            window.start_window_resize(edge);
        },
    );
    let across = |strip: Stateful<Div>| strip.left(margins.left).right(margins.right).h(GRIP);
    let along = |strip: Stateful<Div>| strip.top(margins.top).bottom(margins.bottom).w(GRIP);
    match edge {
        ResizeEdge::Top => across(strip).top(outer(margins.top)),
        ResizeEdge::Bottom => across(strip).bottom(outer(margins.bottom)),
        ResizeEdge::Left => along(strip).left(outer(margins.left)),
        ResizeEdge::Right => along(strip).right(outer(margins.right)),
        ResizeEdge::TopLeft => strip
            .size(reach)
            .top(outer(margins.top))
            .left(outer(margins.left)),
        ResizeEdge::TopRight => strip
            .size(reach)
            .top(outer(margins.top))
            .right(outer(margins.right)),
        ResizeEdge::BottomLeft => strip
            .size(reach)
            .bottom(outer(margins.bottom))
            .left(outer(margins.left)),
        ResizeEdge::BottomRight => strip
            .size(reach)
            .bottom(outer(margins.bottom))
            .right(outer(margins.right)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiled(top: bool, right: bool, bottom: bool, left: bool) -> WindowFrame {
        WindowFrame {
            tiling: Some(Tiling {
                top,
                left,
                right,
                bottom,
            }),
            margin: MARGIN,
        }
    }

    const SURFACE: Size<Pixels> = Size {
        width: px(1000.0),
        height: px(700.0),
    };

    #[test]
    fn free_window_has_all_margins_corners_and_grips() {
        let frame = tiled(false, false, false, false);
        assert_eq!(frame.margins(), Edges::all(MARGIN));
        assert_eq!(frame.corners(), Corners::all(RADIUS));
        assert_eq!(frame.inner_size(SURFACE), size(px(920.0), px(620.0)));
        if !cfg!(target_os = "macos") {
            let win = size(px(860.0), px(640.0));
            assert_eq!(frame.inner_size(WindowFrame::surface_for(win)), win);
        }
        assert!(EDGES.into_iter().all(|edge| frame.can_resize(edge)));
        let region = frame.input_region(SURFACE);
        assert_eq!(region.origin, point(px(30.0), px(30.0)));
        assert_eq!(region.size, size(px(940.0), px(640.0)));
    }

    #[test]
    fn maximized_window_drops_frame() {
        let frame = tiled(true, true, true, true);
        assert_eq!(frame.margins(), Edges::default());
        assert_eq!(frame.corners(), Corners::default());
        assert_eq!(frame.inner_size(SURFACE), SURFACE);
        assert!(!EDGES.into_iter().any(|edge| frame.can_resize(edge)));
    }

    #[test]
    fn server_frame_is_left_alone() {
        let frame = WindowFrame::default();
        assert_eq!(frame.inner_size(SURFACE), SURFACE);
        assert_eq!(frame.corners(), Corners::default());
        assert!(!frame.can_resize(ResizeEdge::Top));
    }

    #[test]
    fn shadow_fits_within_margin() {
        for layer in shadow(true) {
            let reach = layer.offset.y + layer.spread_radius + layer.blur_radius * 3.0;
            assert!(reach <= MARGIN, "{reach:?}");
        }
    }
}

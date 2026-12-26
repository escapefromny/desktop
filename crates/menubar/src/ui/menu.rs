//! The popup under the bar. It is as wide as the bar and see-through, and the
//! open menu and its flyouts are drawn in it, so going from one menu to the
//! next is a redraw, not another window. It takes the pointer only where a
//! menu is drawn.
use std::time::Instant;

use gpui::{
    div, popup::*, prelude::*, px, rgba, size, Bounds, Context, Entity, FocusHandle, KeyDownEvent, Pixels, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowKind, WindowOptions,
};

use super::bar::{listen, Bar};
use super::head;
use super::row::{row, sign};
use super::style::{self, BAR};
use crate::column::{Column, ARROW, FRAME};
use crate::geometry::{rect, Rect};
use crate::log;

pub struct MenuView {
    bar: Entity<Bar>,
    focus: FocusHandle,
    /// Where it takes the pointer now.
    region: Option<Vec<Rect>>,
}

fn bounds(r: Rect) -> Bounds<Pixels> {
    Bounds::new(gpui::point(px(r.x), px(r.y)), size(px(r.w), px(r.h)))
}

/// The arrow over an end of a menu that has more rows there.
fn arrow(art: &'static str) -> gpui::Div {
    div().absolute().left_0().w_full().h(px(ARROW)).bg(rgba(style::MENU_FILL | 0xFF)).flex().items_center().justify_center()
        .child(sign(art, style::TEXT))
}

/// `lit`: with its highlight.
fn panel(column: &Column, lit: bool) -> impl IntoElement {
    let r = column.rect;
    let (above, below) = column.more();
    // Only the rows in sight, clipped inside the frame.
    let seen = (0..column.rows.len()).filter(|&i| {
        let row = column.row(i);
        row.bottom() > r.y && row.y < r.bottom()
    });
    div().absolute().left(px(r.x)).top(px(r.y - BAR)).w(px(r.w)).h(px(r.h)).rounded(px(FRAME + 6.)).shadow_lg()
        .bg(rgba(style::MENU_FILL)).border_1().border_color(rgba(style::MENU_EDGE)).overflow_hidden()
        .children(column.head.as_ref().map(|h| {
            let at = column.head_rect();
            div().absolute().left(px(at.x - r.x - 1.)).top(px(at.y - r.y - 1.)).w(px(at.w)).h(px(at.h)).child(head::draw(h))
        }))
        .children(seen.map(|i| row(column, i, lit)))
        .when(above, |d| d.child(arrow(style::UP).top_0().rounded_t(px(FRAME + 5.))))
        .when(below, |d| d.child(arrow(style::DOWN).bottom_0().rounded_b(px(FRAME + 5.))))
}

impl Render for MenuView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = self.bar.read(cx);
        let columns = bar.track.columns();
        let leaving = bar.leaving.as_ref();
        if leaving.is_some() {
            window.request_animation_frame();
        }
        let ghost = leaving.map(|l| {
            let look = l.look(Instant::now());
            // Only the chosen row blinks, not the rows that led to it.
            let panels = l.menu.columns.iter().enumerate().map(|(i, c)| panel(c, look.lit || l.menu.chosen != Some(i)));
            div().absolute().size_full().opacity(look.opacity).children(panels.collect::<Vec<_>>())
        });
        let whole = window.bounds().size;
        // All of it while something is held: the compositor closes a popup
        // when the button is let go outside of where it takes the pointer.
        let held = bar.track.holds().then(|| vec![rect(0.0, 0.0, whole.width.into(), whole.height.into())]);
        let region: Vec<Rect> = held.unwrap_or_else(|| columns.iter().map(|c| rect(c.rect.x, c.rect.y - BAR, c.rect.w, c.rect.h)).collect());
        if self.region.as_ref() != Some(&region) {
            window.set_input_region(Some(&region.iter().copied().map(bounds).collect::<Vec<_>>()));
            self.region = Some(region);
        }
        div().size_full().relative().track_focus(&self.focus).font(bar.font.clone())
            .text_size(px(style::MENU_SIZE)).text_color(rgba(style::TEXT))
            .children(columns.iter().map(|c| panel(c, true)).collect::<Vec<_>>())
            .children(ghost)
            .child(listen(self.bar.clone(), BAR, false))
            .on_key_down(cx.listener(|view, e: &KeyDownEvent, _, cx| {
                let (key, m) = (&e.keystroke, e.keystroke.modifiers);
                if (m.control || m.platform) && key.key == "v" {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        view.bar.update(cx, |bar, cx| bar.paste(&text, cx));
                    }
                } else if !(m.control || m.alt || m.platform) {
                    view.bar.update(cx, |bar, cx| bar.key(&key.key, key.key_char.as_deref(), cx));
                }
            }))
    }
}

/// Opens the popup, `wide` by `tall`, below the bar in `window`.
pub fn open(bar: Entity<Bar>, (wide, tall): (f32, f32), window: &mut Window, cx: &mut Context<Bar>) {
    let options = WindowOptions {
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(bounds(rect(0.0, 0.0, wide, tall)))),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        kind: WindowKind::AnchoredPopup(PopupOptions {
            parent: window.window_handle(),
            anchor_rect: bounds(rect(0.0, 0.0, wide, BAR)),
            anchor: PopupAnchor::BottomLeft,
            gravity: PopupGravity::BottomRight,
            constraint_adjustment: PopupConstraintAdjustment::empty(),
            offset: gpui::point(px(0.), px(0.)),
            grab: true,
        }),
        ..Default::default()
    };
    let owner = bar.downgrade();
    let popup = cx.open_window(options, move |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|cx| {
            cx.observe(&bar, |_, _, cx| cx.notify()).detach();
            MenuView { bar, focus, region: None }
        })
    });
    cx.spawn(async move |_, cx| {
        let opened = match popup.await {
            Ok(popup) => popup.entity(cx).and_then(|view| owner.update(cx, |bar, cx| bar.opened(popup, &view, cx))),
            Err(e) => Err(e),
        };
        if let Err(e) = opened {
            log::line(format_args!("could not open the menus' window: {e}"));
            let _ = owner.update(cx, |bar, cx| {
                bar.track.close();
                cx.notify();
            });
        }
    })
    .detach();
}

//! The popup menus are in. It is as large as the room they have and
//! see-through, and the open menu and its flyouts are drawn in it, so going
//! from one menu to the next is a redraw, not another window. It takes the
//! pointer only where a menu is drawn.
use std::time::Instant;

use gpui::{
    div, popup::PopupOptions, prelude::*, px, size, AnyElement, App, Bounds, Context, Entity, FocusHandle, KeyDownEvent, Pixels, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowKind, WindowOptions,
};

use super::column::{Column, ARROW, FRAME};
use super::head::Head;
use super::host::{Host, Menus};
use super::listen::listen;
use super::row::row;
use super::rows::Acts;
use crate::art::sign;
use crate::geometry::{rect, Rect};
use crate::style;
use crate::theme::Theme;

#[derive(Debug)]
pub struct MenuView<H> {
    host: Entity<H>,
    /// Its top in the titles' coordinates.
    top: f32,
    focus: FocusHandle,
    /// Where it takes the pointer now.
    region: Option<Vec<Rect>>,
}

impl<H: Host> MenuView<H> {
    pub fn host(&self) -> &Entity<H> {
        &self.host
    }
}

/// `r` as gpui has it.
pub fn bounds(r: Rect) -> Bounds<Pixels> {
    Bounds::new(gpui::point(px(r.x), px(r.y)), size(px(r.w), px(r.h)))
}

/// The arrow over an end of a menu that has more rows there.
fn arrow(art: &'static str, theme: &Theme) -> gpui::Div {
    div().absolute().left_0().w_full().h(px(ARROW)).bg(theme.fill).flex().items_center().justify_center()
        .child(sign(art, theme.text))
}

/// In a popup with its top at `top`. `lit`: with its highlight.
fn panel<A: Acts>(column: &Column<A>, top: f32, lit: bool, theme: &Theme) -> impl IntoElement {
    let r = column.rect;
    let (above, below) = column.more();
    // Only the rows in sight, clipped inside the frame.
    let seen = (0..column.rows.len()).filter(|&i| {
        let row = column.row(i);
        row.bottom() > r.y && row.y < r.bottom()
    });
    div().absolute().left(px(r.x)).top(px(r.y - top)).w(px(r.w)).h(px(r.h)).rounded(px(FRAME + 6.)).shadow_lg()
        .bg(theme.fill).border_1().border_color(theme.edge).overflow_hidden()
        .children(column.head.as_ref().map(|h| {
            let at = column.head_rect();
            div().absolute().left(px(at.x - r.x - 1.)).top(px(at.y - r.y - 1.)).w(px(at.w)).h(px(at.h)).child(h.draw(theme))
        }))
        .children(seen.map(|i| row(column, i, lit, theme)))
        .when(above, |d| d.child(arrow(style::UP, theme).top_0().rounded_t(px(FRAME + 5.))))
        .when(below, |d| d.child(arrow(style::DOWN, theme).bottom_0().rounded_b(px(FRAME + 5.))))
}

/// The open menus, and the one on its way out, in a window or a popup with its
/// top at `top`.
pub(crate) fn drawn<A: Acts>(menus: &Menus<A>, top: f32, theme: &Theme, window: &mut Window) -> Vec<AnyElement> {
    let mut all: Vec<_> = menus.track.columns().iter().map(|c| panel(c, top, true, theme).into_any_element()).collect();
    if let Some(l) = &menus.leaving {
        window.request_animation_frame();
        let look = l.look(Instant::now());
        // Only the chosen row blinks, not the rows that led to it.
        let panels = l.menu.columns.iter().enumerate().map(|(i, c)| panel(c, top, look.lit || l.menu.chosen != Some(i), theme));
        all.push(div().absolute().size_full().opacity(look.opacity).children(panels.collect::<Vec<_>>()).into_any_element());
    }
    all
}

/// Has the menus do what a key does in them.
pub(crate) fn typed<H: Host>(host: &Entity<H>, e: &KeyDownEvent, cx: &mut App) {
    let (key, m) = (&e.keystroke, e.keystroke.modifiers);
    if (m.control || m.platform) && key.key == "v" {
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            host.update(cx, |host, cx| host.paste(&text, cx));
        }
    } else if !(m.control || m.alt || m.platform) {
        host.update(cx, |host, cx| host.key(&key.key, key.key_char.as_deref(), cx));
    }
}

impl<H: Host> Render for MenuView<H> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let (menus, top) = (self.host.read(cx).menus(), self.top);
        let columns = menus.track.columns();
        let whole = window.bounds().size;
        // All of it while something is held: the compositor closes a popup
        // when the button is let go outside of where it takes the pointer.
        let held = menus.track.holds().then(|| vec![rect(0.0, 0.0, whole.width.into(), whole.height.into())]);
        let region: Vec<Rect> = held.unwrap_or_else(|| columns.iter().map(|c| rect(c.rect.x, c.rect.y - top, c.rect.w, c.rect.h)).collect());
        if self.region.as_ref() != Some(&region) {
            window.set_input_region(Some(&region.iter().copied().map(bounds).collect::<Vec<_>>()));
            self.region = Some(region);
        }
        let panels = drawn(menus, top, &theme, window);
        div().size_full().relative().track_focus(&self.focus).font(menus.font.clone())
            .text_size(px(style::MENU_SIZE)).text_color(theme.text)
            .children(panels)
            .child(listen(self.host.clone(), top, false))
            .on_key_down(cx.listener(|view, e: &KeyDownEvent, _, cx| typed(&view.host, e, cx)))
    }
}

/// Opens the popup for `host`'s menus, of `size` and where `popup` says, with
/// its top at `top` in the titles' coordinates. The host is to be told once it
/// is up ([`Host::opened`]).
pub fn open<H: Host>(
    host: Entity<H>, size: (f32, f32), top: f32, popup: PopupOptions, cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MenuView<H>>>> {
    let options = WindowOptions {
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(bounds(rect(0.0, 0.0, size.0, size.1)))),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        kind: WindowKind::AnchoredPopup(popup),
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|cx| {
            cx.observe(&host, |_, _, cx| cx.notify()).detach();
            MenuView { host, top, focus, region: None }
        })
    })
}

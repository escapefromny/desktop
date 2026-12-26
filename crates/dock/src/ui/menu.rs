//! A tile's right-click menu: a real popup window, so it can leave the
//! dock's window. The host says what is in it ([`crate::model::menu`] lays
//! out its rows). A submenu opens in place, so the window is as tall as its
//! tallest submenu needs, and only takes clicks where it is drawn.
use gpui::{
    AnyElement, AnyWindowHandle, App, Bounds, Context, FocusHandle, KeyDownEvent, MouseButton,
    Pixels, SharedString, Task, TextRun, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowHandle, WindowKind, WindowOptions, div, point, popup::*, prelude::*,
    px, rgba,
};

use crate::geometry::rect;
use crate::link::Outbox;
use crate::model::menu::{self, FRAME, ROW, RULE, Row};
use crate::protocol::MenuEntry;

const FONT: f32 = 13.0;
/// The labels' width is kept between these.
const NARROWEST: f64 = 120.0;
const WIDEST: f64 = 420.0;
/// Room beside a label: the check mark's column and the submenu's arrow.
const MARKS: f64 = 18.0 + 40.0;

pub struct Menu {
    key: String,
    entries: Vec<MenuEntry>,
    /// The open submenu: there is never more than one.
    open: Option<usize>,
    /// The input region was set for this submenu.
    region: Option<Option<usize>>,
    focus: FocusHandle,
    outbox: Outbox,
}

impl std::fmt::Debug for Menu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Menu")
            .field("key", &self.key)
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

impl Menu {
    fn row(&self, i: usize, row: Row, cx: &mut Context<Self>) -> AnyElement {
        let base = |mark: &'static str, label: String| {
            let mark = div().w(px(18.)).flex_none().child(mark);
            let label = div()
                .flex_1()
                .whitespace_nowrap()
                .overflow_hidden()
                .child(SharedString::from(label));
            div()
                .h(px(ROW as f32))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .child(mark)
                .child(label)
        };
        match row {
            Row::Separator => div()
                .h(px(RULE as f32))
                .px(px(8.))
                .flex()
                .items_center()
                .child(div().w_full().h(px(1.)).bg(rgba(0xFFFF_FF26)))
                .into_any_element(),
            Row::Title(label) => base("", label)
                .text_color(rgba(0xFFFF_FF8C))
                .into_any_element(),
            Row::Item {
                ref label,
                sensitive: false,
                ..
            } => base("", label.clone())
                .text_color(rgba(0xFFFF_FF59))
                .into_any_element(),
            Row::Item {
                ref label, checked, ..
            } => {
                let said = menu::picked(&self.key, &row);
                base(if checked { "✓" } else { "" }, label.clone())
                    .id(i)
                    .hover(|s| s.bg(rgba(0x3584_E4FF)))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |m, _, window, _| {
                            window.remove_window();
                            if let Some(message) = &said {
                                m.outbox.send(message);
                            }
                        }),
                    )
                    .into_any_element()
            }
            Row::Submenu { label, index, open } => base("", label)
                .child(if open { "▾" } else { "▸" })
                .id(i)
                .hover(|s| s.bg(rgba(0xFFFF_FF1F)))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |m, _, _, cx| {
                        m.open = if m.open == Some(index) {
                            None
                        } else {
                            Some(index)
                        };
                        cx.notify();
                    }),
                )
                .into_any_element(),
        }
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = menu::rows(&self.entries, self.open);
        let tall = menu::height(&rows) + 2.0 * FRAME;
        if self.region != Some(self.open) {
            self.region = Some(self.open);
            let size = window.bounds().size;
            let (w, h) = (f64::from(size.width), f64::from(size.height));
            window.set_input_region(Some(&[rect(0.0, (h - tall).max(0.0), w, tall)]));
        }
        // An open submenu's rows sit together on a lighter ground.
        let mut out: Vec<AnyElement> = vec![];
        let mut group: Vec<AnyElement> = vec![];
        let flush = |group: &mut Vec<AnyElement>, out: &mut Vec<AnyElement>| {
            if !group.is_empty() {
                let rows = std::mem::take(group);
                out.push(
                    div()
                        .bg(rgba(0xFFFF_FF0F))
                        .rounded(px(6.))
                        .children(rows)
                        .into_any_element(),
                );
            }
        };
        for (i, (depth, row)) in rows.into_iter().enumerate() {
            let element = self.row(i, row, cx);
            if depth > 0 {
                group.push(element);
            } else {
                flush(&mut group, &mut out);
                out.push(element);
            }
        }
        flush(&mut group, &mut out);
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, e: &KeyDownEvent, window, _| {
                if e.keystroke.key == "escape" {
                    window.remove_window();
                }
            }))
            .child(
                div()
                    .h(px(tall as f32))
                    .p(px(FRAME as f32 - 1.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgba(0xFFFF_FF26))
                    .bg(rgba(0x2828_28F2))
                    .text_color(gpui::white())
                    .text_size(px(FONT))
                    .line_height(px(18.))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .children(out),
            )
    }
}

/// The widest label, measured with the dock window's font, within bounds.
fn label_width(entries: &[MenuEntry], window: &Window) -> f64 {
    let font = window.text_style().font();
    menu::labels(entries)
        .into_iter()
        .map(|l| {
            let run = TextRun {
                len: l.len(),
                font: font.clone(),
                color: gpui::white(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            f64::from(
                window
                    .text_system()
                    .shape_line(l.into(), px(FONT), &[run], None)
                    .width,
            )
        })
        .fold(NARROWEST, f64::max)
        .min(WIDEST)
}

/// Opens the menu for `key` above `icon` in the dock window `window`.
pub fn open(
    key: String,
    entries: Vec<MenuEntry>,
    icon: Bounds<Pixels>,
    window: &Window,
    parent: AnyWindowHandle,
    outbox: Outbox,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<Menu>>> {
    let wide = (label_width(&entries, window) + MARKS + 2.0 * FRAME).ceil();
    let size = rect(0.0, 0.0, wide, menu::tallest(&entries) + 2.0 * FRAME);
    let options = WindowOptions {
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(size)),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        kind: WindowKind::AnchoredPopup(PopupOptions {
            parent,
            anchor_rect: icon,
            anchor: PopupAnchor::Top,
            gravity: PopupGravity::Top,
            constraint_adjustment: PopupConstraintAdjustment::SLIDE_X,
            offset: point(px(0.), px(-8.)),
            grab: true,
        }),
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|_| Menu {
            key,
            entries,
            open: None,
            region: None,
            focus,
            outbox,
        })
    })
}

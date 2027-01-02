//! Compact libadwaita popover dropdown picker.

use gpui::{
    Context, MouseButton, ParentElement, SharedString, Styled, Window, anchored, deferred, div,
    point, prelude::*, px,
};

use super::SettingsView;
use crate::title_bar;

/// Identifies which dropdown popover is currently open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropdownId {
    StackSort(usize),
}

pub struct DropdownOption {
    pub value: &'static str,
    pub label: &'static str,
}

impl SettingsView {
    pub(super) fn render_dropdown(
        &self,
        id: DropdownId,
        options: &[DropdownOption],
        selected: &str,
        on_select: impl Fn(&mut SettingsView, &'static str, &mut Context<Self>) + Clone + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let palette = self.palette();
        let hoverable = title_bar::mouse_is_inside(window);
        let current_label = options
            .iter()
            .find(|o| o.value == selected)
            .map_or(selected, |o| o.label)
            .to_owned();
        let is_open = self.open_dropdown == Some(id);

        let trigger = div()
            .id(SharedString::from(format!("dropdown-{id:?}")))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .h(px(28.0))
            .min_w(px(128.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .bg(palette.control_bg)
            .border_1()
            .border_color(if is_open {
                palette.accent_bg
            } else {
                palette.control_border
            })
            .text_size(px(12.0))
            .text_color(palette.window_fg)
            .cursor_pointer()
            .when(hoverable, |el| {
                el.hover(move |s| s.bg(palette.control_hover))
            })
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(cx.listener(move |view, _, _, cx| {
                view.open_dropdown = if view.open_dropdown == Some(id) {
                    None
                } else {
                    Some(id)
                };
                cx.notify();
            }))
            .child(div().min_w_0().truncate().child(current_label))
            .child(div().flex_none().text_color(palette.muted_fg).child("▾"));

        let popover = is_open.then(|| {
            let rows: Vec<_> = options
                .iter()
                .enumerate()
                .map(|(index, opt)| {
                    let value = opt.value;
                    let is_chosen = value == selected;
                    let on_select = on_select.clone();
                    div()
                        .id(("dropdown-item", index))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .h(px(28.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .text_size(px(12.5))
                        .text_color(palette.window_fg)
                        .cursor_pointer()
                        .when(is_chosen, |row| row.bg(palette.popover_hover))
                        .when(hoverable && !is_chosen, |row| {
                            row.hover(move |s| s.bg(palette.popover_hover))
                        })
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.open_dropdown = None;
                            on_select(view, value, cx);
                            cx.notify();
                        }))
                        .child(opt.label)
                        .children(is_chosen.then(|| div().text_color(palette.accent_bg).child("✓")))
                })
                .collect();

            let panel = div()
                .id("dropdown-panel")
                .occlude()
                .flex()
                .flex_col()
                .min_w(px(156.0))
                .p(px(4.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(palette.popover_border)
                .bg(palette.popover_bg)
                .shadow_lg()
                .text_color(palette.popover_fg)
                .children(rows);

            let backdrop = div()
                .size(window.viewport_size().width)
                .h(window.viewport_size().height)
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|view, _, window: &mut Window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        view.open_dropdown = None;
                        cx.notify();
                    }),
                );

            div()
                .child(
                    deferred(anchored().position(point(px(0.0), px(0.0))).child(backdrop))
                        .with_priority(1),
                )
                .child(
                    deferred(anchored().snap_to_window_with_margin(px(16.0)).child(panel))
                        .with_priority(2),
                )
        });

        div().child(trigger).children(popover)
    }
}

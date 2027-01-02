//! Reusable libadwaita-styled GPUI primitives (boxed-list cards, rows,
//! switches, buttons, segmented controls, and status badges).

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla, IntoElement, MouseButton,
    ParentElement, SharedString, Stateful, Styled, Window, div, prelude::*, px,
};

use crate::palette::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    Normal,
    Accent,
    Destructive,
}

/// Section header above a libadwaita boxed-list card.
pub fn group_heading(
    title: impl Into<SharedString>,
    subtitle: Option<&str>,
    palette: &Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .mb(px(6.0))
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(FontWeight::BOLD)
                .text_color(palette.window_fg)
                .child(title.into()),
        )
        .children(subtitle.map(|text| {
            div()
                .text_size(px(12.0))
                .text_color(palette.muted_fg)
                .child(text.to_owned())
        }))
}

/// Libadwaita boxed-list card wrapping rows separated by 1px hairline dividers.
pub fn card(rows: Vec<AnyElement>, palette: &Palette) -> Div {
    let mut container = div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(12.0))
        .bg(palette.card_bg)
        .border_1()
        .border_color(palette.card_border)
        .overflow_hidden();

    for (idx, row) in rows.into_iter().enumerate() {
        if idx > 0 {
            container = container.child(div().h(px(1.0)).w_full().bg(palette.row_separator));
        }
        container = container.child(row);
    }
    container
}

/// Standard libadwaita action row: title + optional subtitle on the left, control on the right.
pub fn action_row(
    title: impl Into<SharedString>,
    subtitle: Option<&str>,
    trailing: impl IntoElement,
    palette: &Palette,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .min_h(px(50.0))
        .px(px(14.0))
        .py(px(10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(palette.window_fg)
                        .child(title.into()),
                )
                .children(subtitle.map(|text| {
                    div()
                        .text_size(px(11.5))
                        .text_color(palette.muted_fg)
                        .child(text.to_owned())
                })),
        )
        .child(div().flex_none().child(trailing))
}

/// Libadwaita pill switch with white circular thumb.
pub fn switch(
    id: impl Into<ElementId>,
    on: bool,
    palette: &Palette,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (track, knob) = if on {
        (palette.accent_bg, gpui::white())
    } else {
        (palette.trough, palette.knob_off)
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .when(on, |s| s.justify_end())
        .w(px(42.0))
        .h(px(24.0))
        .p(px(3.0))
        .rounded_full()
        .bg(track)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(on_toggle)
        .child(div().size(px(18.0)).rounded_full().bg(knob))
}

/// Libadwaita pill/rounded button.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tone: ButtonTone,
    palette: &Palette,
    hoverable: bool,
) -> Stateful<Div> {
    let (bg, fg, border, hover_bg) = match tone {
        ButtonTone::Normal => (
            palette.control_bg,
            palette.window_fg,
            palette.control_border,
            palette.control_hover,
        ),
        ButtonTone::Accent => (
            palette.accent_bg,
            palette.accent_fg,
            palette.accent_bg,
            palette.accent_bg.opacity(0.88),
        ),
        ButtonTone::Destructive => (
            palette.destructive_fg.opacity(0.14),
            palette.destructive_fg,
            palette.destructive_fg.opacity(0.32),
            palette.destructive_fg.opacity(0.24),
        ),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px(px(11.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .cursor_pointer()
        .when(hoverable, |el| el.hover(move |s| s.bg(hover_bg)))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .child(label.into())
}

/// Compact icon/action button (e.g. reorder arrows or remove button).
pub fn icon_button(
    id: impl Into<ElementId>,
    symbol: &'static str,
    disabled: bool,
    destructive: bool,
    palette: &Palette,
    hoverable: bool,
) -> Stateful<Div> {
    let fg = if disabled {
        palette.muted_fg.opacity(0.45)
    } else if destructive {
        palette.destructive_fg
    } else {
        palette.window_fg
    };
    let hover = if destructive {
        palette.destructive_fg.opacity(0.16)
    } else {
        palette.control_hover
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(26.0))
        .rounded(px(6.0))
        .bg(palette.control_bg)
        .border_1()
        .border_color(palette.control_border)
        .text_size(px(12.0))
        .text_color(fg)
        .when(!disabled, |el| {
            el.cursor_pointer()
                .when(hoverable, |el| el.hover(move |s| s.bg(hover)))
        })
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .child(symbol)
}

pub use super::segmented::segmented;

/// Colored pill badge for service/check status.
pub fn status_badge(label: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .px(px(9.0))
        .py(px(3.0))
        .rounded_full()
        .bg(color.opacity(0.15))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(div().size(px(7.0)).rounded_full().bg(color))
        .child(label.into())
}

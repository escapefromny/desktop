//! Compact libadwaita segmented control for 2–3 mutually exclusive choices.

use std::rc::Rc;

use gpui::{
    App, Div, FontWeight, MouseButton, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};

use crate::palette::Palette;

pub fn segmented(
    id_prefix: impl Into<SharedString>,
    options: &[(&'static str, &'static str)],
    selected: &str,
    palette: &Palette,
    hoverable: bool,
    on_pick: impl Fn(&&'static str, &mut Window, &mut App) + 'static,
) -> Div {
    let prefix: SharedString = id_prefix.into();
    let on_pick = Rc::new(on_pick);
    let active_bg = palette.accent_bg;
    let active_fg = palette.accent_fg;
    let hover_bg = palette.control_hover;

    let mut group = div()
        .flex()
        .flex_none()
        .items_center()
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(7.0))
        .bg(palette.control_bg)
        .border_1()
        .border_color(palette.control_border);

    for &(value, label) in options {
        let is_selected = value == selected;
        let on_pick = on_pick.clone();
        let seg_id = SharedString::from(format!("{prefix}-{value}"));
        let btn = div()
            .id(seg_id)
            .flex()
            .items_center()
            .justify_center()
            .h(px(24.0))
            .px(px(9.0))
            .rounded(px(5.0))
            .text_size(px(12.0))
            .font_weight(if is_selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if is_selected {
                active_fg
            } else {
                palette.window_fg
            })
            .when(is_selected, |el| el.bg(active_bg))
            .when(!is_selected && hoverable, |el| {
                el.hover(move |s| s.bg(hover_bg))
            })
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, window, cx| on_pick(&value, window, cx))
            .child(label);
        group = group.child(btn);
    }
    group
}

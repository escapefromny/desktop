//! Window chrome and `Render` implementation for [`SettingsView`]: sidebar,
//! header bar, drag regions, error banner, and scrollable content pane.

use gpui::{
    AnyElement, Context, Corners, Div, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Render, SharedString, Styled, Window, WindowButton, div,
    prelude::*, px,
};

use efnyui::buttons::{self, Ends};

use super::controls::{ButtonTone, button};
use super::{Section, SettingsView};
use crate::title_bar;
use crate::window_frame::WindowFrame;

const SIDEBAR_WIDTH: Pixels = px(210.0);
const CONTENT_MAX_WIDTH: Pixels = px(660.0);

fn window_buttons(end: &[WindowButton], dark: bool, window: &Window) -> Option<AnyElement> {
    buttons::draw(end, dark, window, |window, _| window.remove_window())
}

impl SettingsView {
    fn render_sidebar(
        &self,
        corners: Corners<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.palette();
        let active = window.is_window_active();
        let hoverable = title_bar::mouse_is_inside(window);
        let ends = Ends::of(window, cx);
        let lights = window_buttons(&ends.left, palette.dark, window);

        let header = div()
            .id("sidebar-titlebar")
            .flex()
            .items_center()
            .h(title_bar::HEIGHT)
            .w_full()
            .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
                if event.click_count == 2 {
                    title_bar::double_click(window);
                } else {
                    window.start_window_move();
                }
            })
            .px(title_bar::BUTTONS_INSET)
            .children(lights);

        let nav_row = |section: Section, cx: &mut Context<Self>| {
            let selected = self.section == section;
            div()
                .id(SharedString::from(format!("nav-{section:?}")))
                .flex()
                .items_center()
                .gap(px(10.0))
                .h(px(36.0))
                .px(px(12.0))
                .rounded(px(8.0))
                .text_size(px(13.5))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(palette.sidebar_fg)
                .cursor_pointer()
                .when(selected, |el| el.bg(palette.sidebar_selected))
                .when(!selected && hoverable, |el| {
                    el.hover(move |s| s.bg(palette.sidebar_hover))
                })
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.section = section;
                    view.open_dropdown = None;
                    view.recording_shortcut = None;
                    if section == Section::Health {
                        view.refresh_health(cx);
                    }
                    cx.notify();
                }))
                .child(div().w(px(18.0)).text_center().child(section.icon()))
                .child(section.title())
        };

        let main_nav: Vec<_> = Section::MAIN.into_iter().map(|s| nav_row(s, cx)).collect();
        let health_nav = nav_row(Section::Health, cx);

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(SIDEBAR_WIDTH)
            .h_full()
            .rounded_tl(corners.top_left)
            .rounded_bl(corners.bottom_left)
            .bg(if active {
                palette.sidebar_bg
            } else {
                palette.sidebar_away_bg
            })
            .border_r_1()
            .border_color(palette.sidebar_border)
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(3.0))
                    .px(px(10.0))
                    .py(px(6.0))
                    .children(main_nav),
            )
            .child(
                div()
                    .flex_none()
                    .border_t_1()
                    .border_color(palette.sidebar_border)
                    .px(px(10.0))
                    .py(px(10.0))
                    .child(health_nav),
            )
    }

    fn render_content(
        &self,
        corners: Corners<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.palette();
        let hoverable = title_bar::mouse_is_inside(window);
        let ends = Ends::of(window, cx);
        let lights = window_buttons(&ends.right, palette.dark, window);
        let header = div()
            .id("content-headerbar")
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(title_bar::HEIGHT)
            .w_full()
            .px(px(16.0))
            .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
                if event.click_count == 2 {
                    title_bar::double_click(window);
                } else {
                    window.start_window_move();
                }
            })
            .child(
                div()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(palette.window_fg)
                    .when(!window.is_window_active(), |title| title.opacity(0.5))
                    .child(self.section.title()),
            )
            .children(lights.map(|lights| {
                div()
                    .absolute()
                    .right(title_bar::BUTTONS_INSET)
                    .h_full()
                    .flex()
                    .items_center()
                    .child(lights)
            }));

        let error = self.error_banner.as_ref().map(|msg| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(10.0))
                .bg(palette.destructive_fg.opacity(0.14))
                .border_1()
                .border_color(palette.destructive_fg.opacity(0.4))
                .text_size(px(12.5))
                .text_color(palette.destructive_fg)
                .child(div().flex_1().min_w_0().child(msg.clone()))
                .child(
                    button(
                        "dismiss-error",
                        "Dismiss",
                        ButtonTone::Destructive,
                        &palette,
                        hoverable,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.error_banner = None;
                        cx.notify();
                    })),
                )
        });

        let body = match self.section {
            Section::General => self.render_general(window, cx),
            Section::MenuBar => self.render_menubar(window, cx),
            Section::Dock => self.render_dock(window, cx),
            Section::Keyboard => self.render_keyboard(window, cx),
            Section::Health => self.render_health(window, cx),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_tr(corners.top_right)
            .rounded_br(corners.bottom_right)
            .bg(palette.window_bg)
            .child(header)
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(18.0))
                            .max_w(CONTENT_MAX_WIDTH)
                            .mx_auto()
                            .px(px(24.0))
                            .py(px(22.0))
                            .children(error)
                            .child(body),
                    ),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette();
        let frame = WindowFrame::of(window);
        let corners = frame.inner_corners();

        let shell = div()
            .key_context("Settings")
            .track_focus(&self.focus_handle)
            .flex()
            .size_full()
            .font_family(self.font_family())
            .text_size(px(13.0))
            .text_color(palette.window_fg)
            .bg(palette.window_bg)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if view.handle_shortcut_capture(&event.keystroke, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                if event.keystroke.key == "escape" && view.open_dropdown.take().is_some() {
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, window, cx| {
                    if view.recording_shortcut.take().is_some() {
                        cx.notify();
                    }
                    window.focus(&view.focus_handle, cx);
                }),
            )
            .child(self.render_sidebar(corners, window, cx))
            .child(self.render_content(corners, window, cx));

        frame.wrap(shell, palette.window_border, window)
    }
}

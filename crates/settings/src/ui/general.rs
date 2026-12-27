//! General settings section: desktop feature switches and live `cabbie` status card.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};

use super::SettingsView;
use super::controls::{ButtonTone, action_row, button, card, group_heading, status_badge, switch};
use crate::cabbie_status::{CabbieStatus, CheckLevel};
use crate::gsettings::keys;
use crate::title_bar;

impl SettingsView {
    pub(super) fn render_general(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let hoverable = title_bar::mouse_is_inside(window);
        let s = &self.settings;

        let features: Vec<AnyElement> = vec![
            action_row(
                "Menu Bar",
                Some("Show the macOS-style menu bar across the top of the screen"),
                switch(
                    "gen-menubar-enabled",
                    s.menubar_enabled,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.menubar_enabled;
                        view.settings.menubar_enabled = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::MENUBAR_ENABLED, next)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Dock",
                Some("Show the floating dock with pinned apps, running apps, and stacks"),
                switch(
                    "gen-dock-enabled",
                    s.dock_enabled,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.dock_enabled;
                        view.settings.dock_enabled = next;
                        view.write_gsetting(move |store| store.set_bool(keys::DOCK_ENABLED, next));
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Mac Keys",
                Some("Remap Command and Option shortcuts through the cabbie daemon"),
                switch(
                    "gen-keyboard-enabled",
                    s.keyboard_enabled,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.keyboard_enabled;
                        view.settings.keyboard_enabled = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::KEYBOARD_ENABLED, next)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Mac Window Buttons",
                Some("Place close, minimize, and zoom traffic lights on the left"),
                switch(
                    "gen-window-buttons-enabled",
                    s.window_buttons_enabled,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.window_buttons_enabled;
                        view.settings.window_buttons_enabled = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::WINDOW_BUTTONS_ENABLED, next)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Mission Control & Launchpad Keys",
                Some("Bind hardware Mission Control and Launchpad function keys"),
                switch(
                    "gen-keys-enabled",
                    s.keys_enabled,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.keys_enabled;
                        view.settings.keys_enabled = next;
                        view.write_gsetting(move |store| store.set_bool(keys::KEYS_ENABLED, next));
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(group_heading(
                        "Desktop Features",
                        Some("Turn EscapeFromNY desktop components on or off"),
                        &palette,
                    ))
                    .child(card(features, &palette)),
            )
            .child(self.render_cabbie_card(hoverable, cx))
    }

    fn render_cabbie_card(&self, hoverable: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let refresh = button(
            "cabbie-refresh",
            if self.cabbie_loading {
                "Refreshing…"
            } else {
                "Refresh"
            },
            ButtonTone::Normal,
            &palette,
            hoverable,
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.refresh_cabbie(cx);
        }));

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .mb(px(6.0))
            .child(group_heading(
                "Cabbie Remapper",
                Some("Systemd user service and diagnostic checks"),
                &palette,
            ))
            .child(refresh);

        let rows = match &self.cabbie {
            None => vec![
                div()
                    .px(px(14.0))
                    .py(px(14.0))
                    .text_size(px(12.5))
                    .text_color(palette.muted_fg)
                    .child("Checking cabbie status…")
                    .into_any_element(),
            ],
            Some(status) => self.cabbie_rows(status),
        };

        div()
            .flex()
            .flex_col()
            .child(header)
            .child(card(rows, &palette))
    }

    fn cabbie_rows(&self, status: &CabbieStatus) -> Vec<AnyElement> {
        let palette = self.palette();
        let (badge_label, badge_color) = if !status.installed {
            ("Not Installed".to_owned(), palette.destructive_bg)
        } else if status.service_active {
            ("Service Active".to_owned(), palette.success_fg)
        } else {
            (
                format!("Service {}", status.service_state),
                palette.warning_fg,
            )
        };

        let mut rows: Vec<AnyElement> = vec![
            action_row(
                "cabbie.service",
                Some(&status.summary),
                status_badge(badge_label, badge_color),
                &palette,
            )
            .into_any_element(),
        ];

        for check in &status.doctor_checks {
            let (tag, color) = match check.level {
                CheckLevel::Pass => ("PASS", palette.success_fg),
                CheckLevel::Warn => ("WARN", palette.warning_fg),
                CheckLevel::Fail => ("FAIL", palette.destructive_bg),
            };
            let detail = (!check.detail.is_empty()).then_some(check.detail.as_str());
            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(14.0))
                .py(px(9.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(palette.window_fg)
                                .child(check.name.clone()),
                        )
                        .children(detail.map(|text| {
                            div()
                                .text_size(px(11.5))
                                .text_color(palette.muted_fg)
                                .child(text.to_owned())
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(color.opacity(0.15))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(color)
                        .child(tag),
                );
            rows.push(row.into_any_element());
        }
        rows
    }
}

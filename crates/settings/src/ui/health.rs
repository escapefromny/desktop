//! Health & Diagnostics section: live status of all EscapeFromNY processes,
//! services, GNOME extension, GTK 4 module, and `cabbie doctor` checks.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};

use super::SettingsView;
use super::controls::{ButtonTone, action_row, button, card, group_heading, status_badge};
use crate::cabbie_status::{CabbieStatus, CheckLevel};
use crate::health::{ComponentHealth, ComponentState};
use crate::title_bar;

impl SettingsView {
    pub(super) fn render_health(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let hoverable = title_bar::mouse_is_inside(window);

        let refresh = button(
            "health-refresh",
            if self.health_loading {
                "Refreshing…"
            } else {
                "Refresh"
            },
            ButtonTone::Normal,
            &palette,
            hoverable,
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.refresh_health(cx);
        }));

        let components_header = div()
            .flex()
            .items_center()
            .justify_between()
            .mb(px(6.0))
            .child(group_heading(
                "Desktop Components",
                Some("Live status of EscapeFromNY services, hosted processes, and modules"),
                &palette,
            ))
            .child(refresh);

        let component_rows = match &self.health {
            None => vec![
                div()
                    .px(px(14.0))
                    .py(px(14.0))
                    .text_size(px(12.5))
                    .text_color(palette.muted_fg)
                    .child("Checking desktop health…")
                    .into_any_element(),
            ],
            Some(snapshot) => snapshot
                .components
                .iter()
                .map(|c| self.component_row(c))
                .collect(),
        };

        let doctor_rows = match &self.health {
            None => vec![
                div()
                    .px(px(14.0))
                    .py(px(14.0))
                    .text_size(px(12.5))
                    .text_color(palette.muted_fg)
                    .child("Running cabbie doctor…")
                    .into_any_element(),
            ],
            Some(snapshot) => self.doctor_rows(&snapshot.cabbie),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(components_header)
                    .child(card(component_rows, &palette)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(group_heading(
                        "Cabbie Doctor",
                        Some("Keyboard remapper permissions, devices, and keymap diagnostics"),
                        &palette,
                    ))
                    .child(card(doctor_rows, &palette)),
            )
    }

    fn component_row(&self, item: &ComponentHealth) -> AnyElement {
        let palette = self.palette();
        let color = match item.state {
            ComponentState::Healthy => palette.success_fg,
            ComponentState::Disabled => palette.muted_fg,
            ComponentState::Warning => palette.warning_fg,
            ComponentState::Error => palette.destructive_fg,
        };
        action_row(
            item.name.clone(),
            Some(&item.detail),
            status_badge(item.badge.clone(), color),
            &palette,
        )
        .into_any_element()
    }

    fn doctor_rows(&self, status: &CabbieStatus) -> Vec<AnyElement> {
        let palette = self.palette();
        let mut rows: Vec<AnyElement> = vec![
            action_row(
                "Summary",
                Some(&status.summary),
                status_badge(
                    if !status.installed {
                        "Not Installed".to_owned()
                    } else if status.failed > 0 {
                        format!("{} Failed", status.failed)
                    } else if status.warnings > 0 {
                        format!("{} Warnings", status.warnings)
                    } else {
                        "All Passed".to_owned()
                    },
                    if !status.installed || status.failed > 0 {
                        palette.destructive_fg
                    } else if status.warnings > 0 {
                        palette.warning_fg
                    } else {
                        palette.success_fg
                    },
                ),
                &palette,
            )
            .into_any_element(),
        ];

        for check in &status.doctor_checks {
            let (tag, color) = match check.level {
                CheckLevel::Pass => ("PASS", palette.success_fg),
                CheckLevel::Warn => ("WARN", palette.warning_fg),
                CheckLevel::Fail => ("FAIL", palette.destructive_fg),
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

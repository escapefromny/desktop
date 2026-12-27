//! App Tray Icons card: discovered live StatusNotifier items + configured `tray.toml` rules.

use gpui::{
    AnyElement, ClickEvent, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};

use super::SettingsView;
use super::controls::{ButtonTone, action_row, button, card, group_heading, icon_button, switch};

impl SettingsView {
    pub(super) fn render_tray_apps_card(&self, hoverable: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let refresh = button(
            "tray-refresh",
            if self.tray_loading {
                "Refreshing…"
            } else {
                "Refresh"
            },
            ButtonTone::Normal,
            &palette,
            hoverable,
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.refresh_tray_items(cx);
        }));

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .mb(px(6.0))
            .child(group_heading(
                "App Tray Icons",
                Some("Hide icons or keep their original colors in tray.toml"),
                &palette,
            ))
            .child(refresh);

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut covered_keys: Vec<String> = Vec::new();

        for (idx, item) in self.live_tray_items.iter().enumerate() {
            let names = item.match_names();
            let hidden = self.tray_config.is_hidden(&names);
            let keep_color = self.tray_config.is_keep_color(&names);
            let key = item.config_key().to_owned();
            let id_owned = item.id.clone();
            let title_owned = item.title.clone();
            let display = item.display_name().to_owned();
            let sub = if !item.id.is_empty() && item.id != display {
                format!("Running • {}", item.id)
            } else {
                "Running".to_owned()
            };
            covered_keys.push(key.clone());
            if !item.id.is_empty() {
                covered_keys.push(item.id.clone());
            }
            if !item.title.is_empty() {
                covered_keys.push(item.title.clone());
            }

            let controls = div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(self.labeled_tray_switch(
                    SharedString::from(format!("tray-live-hide-{idx}")),
                    "Hide",
                    hidden,
                    cx.listener({
                        let id_owned = id_owned.clone();
                        let title_owned = title_owned.clone();
                        let key = key.clone();
                        move |view, _, _, cx| {
                            let names = [id_owned.as_str(), title_owned.as_str()];
                            let next = !view.tray_config.is_hidden(&names);
                            view.tray_config.set_hidden_for(&names, &key, next);
                            view.save_tray_config();
                            cx.notify();
                        }
                    }),
                ))
                .child(self.labeled_tray_switch(
                    SharedString::from(format!("tray-live-color-{idx}")),
                    "Keep Color",
                    keep_color,
                    cx.listener(move |view, _, _, cx| {
                        let names = [id_owned.as_str(), title_owned.as_str()];
                        let next = !view.tray_config.is_keep_color(&names);
                        view.tray_config.set_keep_color_for(&names, &key, next);
                        view.save_tray_config();
                        cx.notify();
                    }),
                ));

            rows.push(action_row(display, Some(&sub), controls, &palette).into_any_element());
        }

        let mut static_keys = self.tray_config.configured_keys();
        for extra in &self.extra_tray_apps {
            if !static_keys.iter().any(|k| k.eq_ignore_ascii_case(extra)) {
                static_keys.push(extra.clone());
            }
        }
        static_keys.retain(|key| !covered_keys.iter().any(|c| c.eq_ignore_ascii_case(key)));

        for (idx, key) in static_keys.into_iter().enumerate() {
            let hidden = self.tray_config.is_hidden(&[&key]);
            let keep_color = self.tray_config.is_keep_color(&[&key]);
            let key_h = key.clone();
            let key_c = key.clone();
            let key_r = key.clone();

            let controls = div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(self.labeled_tray_switch(
                    SharedString::from(format!("tray-cfg-hide-{idx}")),
                    "Hide",
                    hidden,
                    cx.listener(move |view, _, _, cx| {
                        let next = !view.tray_config.is_hidden(&[&key_h]);
                        view.tray_config.set_hidden(&key_h, next);
                        view.save_tray_config();
                        cx.notify();
                    }),
                ))
                .child(self.labeled_tray_switch(
                    SharedString::from(format!("tray-cfg-color-{idx}")),
                    "Keep Color",
                    keep_color,
                    cx.listener(move |view, _, _, cx| {
                        let next = !view.tray_config.is_keep_color(&[&key_c]);
                        view.tray_config.set_keep_color(&key_c, next);
                        view.save_tray_config();
                        cx.notify();
                    }),
                ))
                .child(
                    icon_button(
                        SharedString::from(format!("tray-cfg-rm-{idx}")),
                        "×",
                        false,
                        true,
                        &palette,
                        hoverable,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.tray_config.remove_entry(&key_r);
                        view.extra_tray_apps
                            .retain(|item| !item.eq_ignore_ascii_case(&key_r));
                        view.save_tray_config();
                        cx.notify();
                    })),
                );

            rows.push(
                action_row(key, Some("Configured (not running)"), controls, &palette)
                    .into_any_element(),
            );
        }

        if rows.is_empty() {
            rows.push(
                div()
                    .px(px(14.0))
                    .py(px(12.0))
                    .text_size(px(12.5))
                    .text_color(palette.muted_fg)
                    .child(
                        "No running tray icons discovered. Add an app name below to configure it.",
                    )
                    .into_any_element(),
            );
        }

        let add_row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(10.0))
            .child(self.tray_input.clone())
            .child(
                button("tray-add", "Add", ButtonTone::Accent, &palette, hoverable).on_click(
                    cx.listener(|view, _, _, cx| {
                        view.add_tray_app_from_input(cx);
                    }),
                ),
            );
        rows.push(add_row.into_any_element());

        div()
            .flex()
            .flex_col()
            .child(header)
            .child(card(rows, &palette))
    }

    fn labeled_tray_switch(
        &self,
        id: SharedString,
        label: &'static str,
        on: bool,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Div {
        let palette = self.palette();
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(palette.muted_fg)
                    .child(label),
            )
            .child(switch(id, on, &palette, on_toggle))
    }
}

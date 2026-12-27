//! Menu Bar settings section: enable toggle, bar opacity slider, and built-in status icons.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};

use super::SettingsView;
use super::controls::{action_row, card, group_heading, switch};
use super::slider::SliderKind;
use crate::gsettings::{BUILTIN_MENUBAR_ICONS, keys};
use crate::title_bar;

impl SettingsView {
    pub(super) fn render_menubar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let hoverable = title_bar::mouse_is_inside(window);
        let s = &self.settings;

        let general_rows: Vec<AnyElement> = vec![
            action_row(
                "Enable Menu Bar",
                Some("Run efny-menubar in place of GNOME's top panel"),
                switch(
                    "mb-enabled",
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
                "Bar Opacity",
                Some("Background transparency from fully clear to solid opaque"),
                self.render_slider(SliderKind::MenubarOpacity, s.menubar_opacity, cx),
                &palette,
            )
            .into_any_element(),
        ];

        let builtin_rows: Vec<AnyElement> = BUILTIN_MENUBAR_ICONS
            .iter()
            .map(|&(id, label)| {
                let shown = !s.is_icon_hidden(id);
                action_row(
                    label,
                    None,
                    switch(
                        SharedString::from(format!("mb-icon-{id}")),
                        shown,
                        &palette,
                        cx.listener(move |view, _, _, cx| {
                            let hide = !view.settings.is_icon_hidden(id);
                            let next = view.settings.with_icon_hidden(id, hide);
                            view.settings.menubar_hidden_icons = next.clone();
                            view.write_gsetting(move |store| {
                                store.set_strv(keys::MENUBAR_HIDDEN_ICONS, &next)
                            });
                            cx.notify();
                        }),
                    ),
                    &palette,
                )
                .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(group_heading("Appearance", None, &palette))
                    .child(card(general_rows, &palette)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(group_heading(
                        "Built-in Status Icons",
                        Some("Choose which right-side system indicators appear in the menu bar"),
                        &palette,
                    ))
                    .child(card(builtin_rows, &palette)),
            )
            .child(self.render_tray_apps_card(hoverable, cx))
    }
}

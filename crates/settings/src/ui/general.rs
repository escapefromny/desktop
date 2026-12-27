//! General settings section: desktop feature switches.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, Window, div, px};

use super::SettingsView;
use super::controls::{action_row, card, group_heading, switch};
use crate::gsettings::keys;

impl SettingsView {
    pub(super) fn render_general(&self, _window: &Window, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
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

        div().flex().flex_col().gap(px(22.0)).child(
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
    }
}

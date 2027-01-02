//! Dock settings section: enable/magnification, behavior toggles, and Applications stack.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, Window, div, px};

use super::SettingsView;
use super::controls::{action_row, card, group_heading, segmented, switch};
use super::dock_path::{run_folder_picker, validate_folder_path};
use super::slider::SliderKind;
use crate::gsettings::{FolderStack, keys};
use crate::title_bar;

pub(super) const ORDER_OPTS: &[(&str, &str)] = &[("ascending", "Asc"), ("descending", "Desc")];
pub(super) const DISPLAY_OPTS: &[(&str, &str)] = &[("folder", "Folder"), ("stack", "Stack")];
pub(super) const VIEW_OPTS: &[(&str, &str)] = &[("fan", "Fan"), ("grid", "Grid"), ("list", "List")];

impl SettingsView {
    pub(super) fn render_dock(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let hoverable = title_bar::mouse_is_inside(window);
        let s = &self.settings;

        let top_rows: Vec<AnyElement> = vec![
            action_row(
                "Enable Dock",
                Some("Show the EscapeFromNY dock on the primary display"),
                switch(
                    "dock-enabled",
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
                "Size",
                Some("Resting size of icons in the dock"),
                self.render_slider(SliderKind::DockIconSize, s.dock_icon_size, cx),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Magnification",
                Some("Icon size under the pointer (0 turns magnification off)"),
                self.render_slider(SliderKind::DockMagnification, s.dock_magnification, cx),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Dock Opacity",
                Some("Background of the dock, from fully clear to solid opaque"),
                self.render_slider(SliderKind::DockOpacity, s.dock_opacity, cx),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Grid Opacity",
                Some("Background of stacks that open as a grid"),
                self.render_slider(SliderKind::DockGridOpacity, s.dock_grid_opacity, cx),
                &palette,
            )
            .into_any_element(),
        ];

        let behavior_rows: Vec<AnyElement> = vec![
            action_row(
                "Show Open-App Indicators",
                Some("Draw a dot beneath each running application"),
                switch(
                    "dock-show-indicators",
                    s.dock_show_indicators,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.dock_show_indicators;
                        view.settings.dock_show_indicators = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::DOCK_SHOW_INDICATORS, next)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Animate Opening Applications",
                Some("Bounce icons in the dock while apps launch"),
                switch(
                    "dock-animate-opening",
                    s.dock_animate_opening,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.dock_animate_opening;
                        view.settings.dock_animate_opening = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::DOCK_ANIMATE_OPENING, next)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Show Recent Applications",
                Some("Show up to three recently launched unpinned apps"),
                switch(
                    "dock-show-recent",
                    s.dock_show_recent,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.dock_show_recent;
                        view.settings.dock_show_recent = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::DOCK_SHOW_RECENT, next)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Show Apps Button",
                Some("Show the app grid tile at the start of the dock"),
                switch(
                    "dock-show-apps-button",
                    s.dock_show_apps_button,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.dock_show_apps_button;
                        view.settings.dock_show_apps_button = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::DOCK_SHOW_APPS_BUTTON, next)
                        });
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
                    .child(group_heading("Dock", None, &palette))
                    .child(card(top_rows, &palette)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(group_heading("Behavior & Appearance", None, &palette))
                    .child(card(behavior_rows, &palette)),
            )
            .child(self.render_apps_stack_card(hoverable, cx))
            .child(self.render_folder_stacks_card(hoverable, window, cx))
    }

    fn render_apps_stack_card(&self, hoverable: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let s = &self.settings;
        let rows: Vec<AnyElement> = vec![
            action_row(
                "Show Applications Stack",
                Some("Show an installed-applications stack alongside Trash"),
                switch(
                    "dock-apps-stack",
                    s.dock_stacks_show_applications,
                    &palette,
                    cx.listener(|view, _, _, cx| {
                        let next = !view.settings.dock_stacks_show_applications;
                        view.settings.dock_stacks_show_applications = next;
                        view.write_gsetting(move |store| {
                            store.set_bool(keys::DOCK_STACKS_SHOW_APPLICATIONS, next)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Order",
                None,
                segmented(
                    "apps-order",
                    &[("ascending", "A–Z"), ("descending", "Z–A")],
                    &s.dock_stacks_applications_order,
                    &palette,
                    hoverable,
                    cx.listener(|view, value: &&'static str, _, cx| {
                        let val = (*value).to_owned();
                        view.settings.dock_stacks_applications_order = val.clone();
                        view.write_gsetting(move |store| {
                            store.set_string(keys::DOCK_STACKS_APPLICATIONS_ORDER, &val)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Display As",
                None,
                segmented(
                    "apps-display",
                    DISPLAY_OPTS,
                    &s.dock_stacks_applications_display,
                    &palette,
                    hoverable,
                    cx.listener(|view, value: &&'static str, _, cx| {
                        let val = (*value).to_owned();
                        view.settings.dock_stacks_applications_display = val.clone();
                        view.write_gsetting(move |store| {
                            store.set_string(keys::DOCK_STACKS_APPLICATIONS_DISPLAY, &val)
                        });
                        cx.notify();
                    }),
                ),
                &palette,
            )
            .into_any_element(),
            action_row(
                "View Content As",
                None,
                segmented(
                    "apps-view",
                    VIEW_OPTS,
                    &s.dock_stacks_applications_view,
                    &palette,
                    hoverable,
                    cx.listener(|view, value: &&'static str, _, cx| {
                        let val = (*value).to_owned();
                        view.settings.dock_stacks_applications_view = val.clone();
                        view.write_gsetting(move |store| {
                            store.set_string(keys::DOCK_STACKS_APPLICATIONS_VIEW, &val)
                        });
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
            .child(group_heading("Applications Stack", None, &palette))
            .child(card(rows, &palette))
    }

    pub(super) fn add_folder_stack_path(&mut self, raw: &str, cx: &mut Context<Self>) -> bool {
        match validate_folder_path(raw, &self.settings.dock_stacks) {
            Ok(normalized) => {
                self.folder_error = None;
                self.settings
                    .dock_stacks
                    .push(FolderStack::new_folder(normalized));
                let stacks = self.settings.dock_stacks.clone();
                self.write_gsetting(move |store| store.set_stacks(&stacks));
                cx.notify();
                true
            }
            Err(err) => {
                self.folder_error = Some(err);
                cx.notify();
                false
            }
        }
    }

    pub(super) fn pick_folder_dialog(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::bounded::<Option<String>>(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(run_folder_picker());
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Some(path)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.add_folder_stack_path(&path, cx);
                });
            }
        })
        .detach();
    }
}

//! Keyboard settings section: Mac Keys & Mission Control/Launchpad toggles,
//! brief cabbie indicator, and interactive key-capture shortcut recorders.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, Window, div, prelude::*, px,
};

use super::SettingsView;
use super::controls::{ButtonTone, action_row, button, card, group_heading, status_badge, switch};
use super::shortcut_slot::ShortcutSlot;
use crate::gsettings::{DesktopSettings, keys};
use crate::shortcut::{self, CaptureResult};
use crate::title_bar;

impl SettingsView {
    pub(super) fn render_keyboard(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let hoverable = title_bar::mouse_is_inside(window);
        let s = &self.settings;

        let (cabbie_label, cabbie_color) = match self.health.as_ref().map(|h| &h.cabbie) {
            None => ("Checking cabbie…", palette.muted_fg),
            Some(st) if !st.installed => ("cabbie not installed", palette.destructive_fg),
            Some(st) if st.service_active => ("cabbie active", palette.success_fg),
            Some(_) => ("cabbie inactive", palette.warning_fg),
        };

        let toggle_rows: Vec<AnyElement> = vec![
            action_row(
                "Enable Mac Keys",
                Some("Remap keyboard shortcuts with cabbie"),
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(status_badge(cabbie_label, cabbie_color))
                    .child(switch(
                        "kb-keyboard-enabled",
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
                    )),
                &palette,
            )
            .into_any_element(),
            action_row(
                "Mission Control & Launchpad Keys",
                Some("Bind Mission Control and Launchpad keys when active"),
                switch(
                    "kb-keys-enabled",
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

        let shortcut_rows: Vec<AnyElement> = ShortcutSlot::ALL
            .into_iter()
            .map(|slot| self.render_shortcut_row(slot, hoverable, cx))
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(group_heading("Keyboard Remapping", None, &palette))
                    .child(card(toggle_rows, &palette)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(group_heading(
                        "Shortcuts",
                        Some("Click a shortcut to record a new key combination. Press Esc to cancel."),
                        &palette,
                    ))
                    .child(card(shortcut_rows, &palette)),
            )
    }

    fn render_shortcut_row(
        &self,
        slot: ShortcutSlot,
        hoverable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette();
        let recording = self.recording_shortcut == Some(slot);
        let current = slot.get(&self.settings);
        let display = if recording {
            "Press shortcut… Esc to cancel".to_owned()
        } else {
            shortcut::format_binding(current)
        };
        let is_disabled = !recording && current.is_empty();

        let recorder = div()
            .id(SharedString::from(format!("sc-rec-{}", slot.key())))
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.0))
            .min_w(px(120.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .bg(if recording {
                palette.accent_bg
            } else {
                palette.control_bg
            })
            .border_1()
            .border_color(if recording {
                palette.accent_bg
            } else {
                palette.control_border
            })
            .text_size(px(12.0))
            .font_weight(if recording {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if recording {
                palette.accent_fg
            } else if is_disabled {
                palette.muted_fg
            } else {
                palette.window_fg
            })
            .cursor_pointer()
            .when(hoverable && !recording, |el| {
                el.hover(move |s| s.bg(palette.control_hover))
            })
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(cx.listener(move |view, _, window, cx| {
                view.open_dropdown = None;
                view.recording_shortcut = if view.recording_shortcut == Some(slot) {
                    None
                } else {
                    window.focus(&view.focus_handle, cx);
                    Some(slot)
                };
                cx.notify();
            }))
            .child(display);

        let clear = button(
            SharedString::from(format!("sc-clear-{}", slot.key())),
            "Clear",
            ButtonTone::Normal,
            &palette,
            hoverable,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.recording_shortcut = None;
            slot.set(&mut view.settings, Vec::new());
            view.write_gsetting(move |store| store.set_strv(slot.key(), &[]));
            cx.notify();
        }));

        let reset = button(
            SharedString::from(format!("sc-reset-{}", slot.key())),
            "Reset",
            ButtonTone::Normal,
            &palette,
            hoverable,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.recording_shortcut = None;
            view.reset_shortcut(slot, cx);
        }));

        let controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(recorder)
            .child(clear)
            .child(reset);

        action_row(slot.label(), Some(slot.description()), controls, &palette).into_any_element()
    }

    pub(super) fn handle_shortcut_capture(
        &mut self,
        keystroke: &gpui::Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(slot) = self.recording_shortcut else {
            return false;
        };
        match shortcut::capture_gpui_keystroke(keystroke) {
            CaptureResult::Cancel => {
                self.recording_shortcut = None;
                cx.notify();
            }
            CaptureResult::Ignore => {}
            CaptureResult::Captured(accel) => {
                let binding = vec![accel];
                slot.set(&mut self.settings, binding.clone());
                self.recording_shortcut = None;
                self.write_gsetting(move |store| store.set_strv(slot.key(), &binding));
                cx.notify();
            }
        }
        true
    }

    fn reset_shortcut(&mut self, slot: ShortcutSlot, cx: &mut Context<Self>) {
        if let Err(err) = self.store.reset(slot.key()) {
            self.error_banner = Some(format!("Failed to reset {}: {err}", slot.label()));
            cx.notify();
            return;
        }
        self.error_banner = None;
        let value = self
            .store
            .get_strv(slot.key())
            .unwrap_or_else(|| slot.get(&DesktopSettings::default()).to_vec());
        slot.set(&mut self.settings, value);
        cx.notify();
    }
}

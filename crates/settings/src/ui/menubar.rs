//! Menu Bar settings section: enable toggle, the logo, bar opacity slider, and built-in status icons.

use std::path::Path;

use anyhow::Context as _;
use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use super::SettingsView;
use super::controls::{ButtonTone, action_row, button, card, group_heading, switch};
use super::dock_path::run_picture_picker;
use super::slider::SliderKind;
use crate::gsettings::{BUILTIN_MENUBAR_ICONS, keys};
use crate::{logo, title_bar};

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
            self.logo_row(hoverable, cx),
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

    fn logo_row(&self, hoverable: bool, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let logo = &self.settings.menubar_logo;
        let about = if logo.is_empty() {
            "Use your own PNG or SVG picture in place of the skull"
        } else if Path::new(logo).is_file() {
            "Your own picture"
        } else {
            "Your picture is gone, so the skull is back"
        };
        let choose = button(
            "mb-logo-choose",
            "Choose…",
            ButtonTone::Normal,
            &palette,
            hoverable,
        )
        .on_click(cx.listener(|view, _, _, cx| view.pick_logo(cx)));
        let skull = (!logo.is_empty()).then(|| {
            button(
                "mb-logo-skull",
                "Use Skull",
                ButtonTone::Normal,
                &palette,
                hoverable,
            )
            .on_click(cx.listener(|view, _, _, cx| view.set_logo(None, cx)))
        });
        let buttons = div().flex().gap(px(8.0)).children(skull).child(choose);
        action_row("Logo", Some(about), buttons, &palette).into_any_element()
    }

    fn pick_logo(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let copied = run_picture_picker().map(|from| {
                let dir = logo::dir().context("HOME is not set")?;
                logo::adopt(Path::new(&from), &dir)
            });
            let _ = tx.send_blocking(copied);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Some(copied)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| match copied {
                    Ok(path) => view.set_logo(Some(&path), cx),
                    Err(err) => {
                        view.error_banner = Some(format!("Logo not changed: {err:#}"));
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Has the menu bar show `path`, one of ours, or the skull, and removes
    /// the picture it had. If that cannot be saved, all stays as it was.
    fn set_logo(&mut self, path: Option<&Path>, cx: &mut Context<Self>) {
        let value = path.map(|p| p.to_string_lossy().into_owned());
        self.write_gsetting(|store| match &value {
            Some(value) => store.set_string(keys::MENUBAR_LOGO, value),
            None => store.reset(keys::MENUBAR_LOGO),
        });
        if self.error_banner.is_none() {
            self.settings.menubar_logo = value.unwrap_or_default();
        }
        if let Some(dir) = logo::dir() {
            logo::tidy(&dir, Some(Path::new(&self.settings.menubar_logo)));
        }
        cx.notify();
    }
}

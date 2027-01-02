//! Top-level GPUI application entry point and [`SettingsView`] state container.

use std::io::Write as _;
use std::path::PathBuf;

use efnyui::theme::{self, Theme};
use gpui::{App, Context, Entity, FocusHandle, Subscription, Window, prelude::*};

use crate::gsettings::{DesktopSettings, Monitor, Store};
use crate::health::HealthSnapshot;
use crate::palette::Palette;
use crate::tray_config::{self, LiveTrayItem, TrayConfig};
use crate::window;

mod chrome;
mod controls;
mod dock;
mod dock_path;
mod dock_stacks;
mod dropdown;
mod general;
mod health;
mod keyboard;
mod menubar;
mod segmented;
mod shortcut_slot;
mod slider;
mod slider_writer;
mod text_edit;
mod text_input;
mod text_input_element;
mod text_input_ime;
mod tray_apps;

use dropdown::DropdownId;
use shortcut_slot::ShortcutSlot;
use slider::SliderState;
use text_input::{TextInput, TextInputEvent};

/// Active sidebar section in the Settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    MenuBar,
    Dock,
    Keyboard,
    Health,
}

impl Section {
    pub(super) const MAIN: [Self; 4] = [Self::General, Self::MenuBar, Self::Dock, Self::Keyboard];

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::MenuBar => "Menu Bar",
            Self::Dock => "Dock",
            Self::Keyboard => "Keyboard",
            Self::Health => "Health",
        }
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Self::General => "⚙",
            Self::MenuBar => "▬",
            Self::Dock => "⊞",
            Self::Keyboard => "⌨",
            Self::Health => "♥",
        }
    }
}

/// Launches the GPUI Settings application and blocks until the window closes.
pub fn run(store: Store, tray_path: PathBuf) -> anyhow::Result<()> {
    gpui_platform::application().run(move |cx: &mut App| {
        theme::follow(say, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        window::open_window(store, tray_path, cx);
        cx.activate(true);
    });
    Ok(())
}

/// Says on stderr what went wrong.
fn say(what: std::fmt::Arguments<'_>) {
    let _ = writeln!(std::io::stderr(), "efny-settings: {what}");
}

/// Root GPUI view for EscapeFromNY Settings.
pub struct SettingsView {
    pub(super) store: Store,
    tray_path: PathBuf,
    palette: Palette,
    font_family: String,
    pub(super) settings: DesktopSettings,
    pub(super) section: Section,
    pub(super) focus_handle: FocusHandle,
    pub(super) sliders: SliderState,
    pub(super) open_dropdown: Option<DropdownId>,
    pub(super) recording_shortcut: Option<ShortcutSlot>,
    pub(super) health: Option<HealthSnapshot>,
    pub(super) health_loading: bool,
    pub(super) tray_config: TrayConfig,
    pub(super) live_tray_items: Vec<LiveTrayItem>,
    pub(super) extra_tray_apps: Vec<String>,
    pub(super) tray_loading: bool,
    pub(super) tray_input: Entity<TextInput>,
    pub(super) folder_input: Entity<TextInput>,
    pub(super) folder_error: Option<String>,
    pub(super) error_banner: Option<String>,
    _monitor: Option<Monitor>,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for SettingsView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsView")
            .field("section", &self.section)
            .finish_non_exhaustive()
    }
}

impl SettingsView {
    pub fn new(
        store: Store,
        tray_path: PathBuf,
        font_family: String,
        settings: DesktopSettings,
        monitor: Option<Monitor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let palette = Palette::from(Theme::get(cx));
        let tray_config = TrayConfig::load_or_default(&tray_path);
        let tray_input =
            cx.new(|cx| TextInput::new("tray-app-input", "App name or tray ID…", palette, cx));
        let folder_input = cx.new(|cx| {
            TextInput::new(
                "folder-stack-input",
                "/path/to/folder or xdg:download",
                palette,
                cx,
            )
        });

        let tray_sub = cx.subscribe(&tray_input, |view, _, event: &TextInputEvent, cx| {
            if *event == TextInputEvent::Submit {
                view.add_tray_app_from_input(cx);
            }
        });
        let folder_sub = cx.subscribe(&folder_input, |view, _, event: &TextInputEvent, cx| {
            if *event == TextInputEvent::Submit {
                view.add_folder_stack_from_input(cx);
            }
        });

        let theme_sub =
            cx.observe_global::<Theme>(|view, cx| view.set_palette(Theme::get(cx).into(), cx));
        let buttons_sub = cx.observe_button_layout_changed(window, |_, _, cx| cx.notify());

        let sliders = SliderState::new(store.clone());
        let mut view = Self {
            store,
            tray_path,
            palette,
            font_family,
            settings,
            section: Section::General,
            focus_handle: cx.focus_handle(),
            sliders,
            open_dropdown: None,
            recording_shortcut: None,
            health: None,
            health_loading: false,
            tray_config,
            live_tray_items: Vec::new(),
            extra_tray_apps: Vec::new(),
            tray_loading: false,
            tray_input,
            folder_input,
            folder_error: None,
            error_banner: None,
            _monitor: monitor,
            _subscriptions: vec![tray_sub, folder_sub, theme_sub, buttons_sub],
        };
        view.refresh_health(cx);
        view.refresh_tray_items(cx);
        view
    }

    pub(super) fn palette(&self) -> Palette {
        self.palette
    }

    pub(super) fn font_family(&self) -> String {
        self.font_family.clone()
    }

    pub fn set_font_family(&mut self, font_family: String, cx: &mut Context<Self>) {
        self.font_family = font_family;
        cx.notify();
    }

    fn set_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        self.palette = palette;
        self.tray_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        self.folder_input
            .update(cx, |input, cx| input.set_palette(palette, cx));
        cx.notify();
    }

    pub fn apply_external_settings(&mut self, mut fresh: DesktopSettings, cx: &mut Context<Self>) {
        self.sliders.preserve_live(&self.settings, &mut fresh);
        self.settings = fresh;
        cx.notify();
    }

    pub(super) fn write_gsetting(&mut self, f: impl FnOnce(&Store) -> anyhow::Result<()>) {
        match f(&self.store) {
            Ok(()) => self.error_banner = None,
            Err(err) => self.error_banner = Some(format!("Failed to save setting: {err}")),
        }
    }

    pub(super) fn save_tray_config(&mut self) {
        match self.tray_config.save(&self.tray_path) {
            Ok(()) => self.error_banner = None,
            Err(err) => self.error_banner = Some(format!("Failed to save tray.toml: {err}")),
        }
    }

    pub(super) fn add_tray_app_from_input(&mut self, cx: &mut Context<Self>) {
        let name = self.tray_input.read(cx).text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        if !self
            .extra_tray_apps
            .iter()
            .any(|k| k.eq_ignore_ascii_case(&name))
        {
            self.extra_tray_apps.push(name);
        }
        self.tray_input.update(cx, |input, cx| input.clear(cx));
        cx.notify();
    }

    pub(super) fn add_folder_stack_from_input(&mut self, cx: &mut Context<Self>) {
        let raw = self.folder_input.read(cx).text().to_owned();
        if self.add_folder_stack_path(&raw, cx) {
            self.folder_input.update(cx, |input, cx| input.clear(cx));
        }
    }

    pub fn set_live_tray_items(&mut self, items: Vec<LiveTrayItem>, cx: &mut Context<Self>) {
        self.live_tray_items = items;
        self.tray_loading = false;
        cx.notify();
    }

    pub(super) fn refresh_health(&mut self, cx: &mut Context<Self>) {
        if self.health_loading {
            return;
        }
        self.health_loading = true;
        cx.notify();
        let rx = crate::health::snapshot_async(self.settings.clone());
        cx.spawn(async move |this, cx| {
            if let Ok(snapshot) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.health = Some(snapshot);
                    view.health_loading = false;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn refresh_tray_items(&mut self, cx: &mut Context<Self>) {
        if self.tray_loading {
            return;
        }
        self.tray_loading = true;
        self.tray_config = TrayConfig::load_or_default(&self.tray_path);
        cx.notify();
        let rx = tray_config::discover_live_items_async();
        cx.spawn(async move |this, cx| {
            if let Ok(items) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.live_tray_items = items;
                    view.tray_loading = false;
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

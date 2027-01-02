//! Horizontal libadwaita slider with live coalesced GSettings updates while dragging.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, DispatchPhase, Entity, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Styled, canvas, div, prelude::*, px,
};

use super::SettingsView;
use super::slider_writer::SliderWriter;
use crate::gsettings::{DesktopSettings, Store, keys};

const TRACK_WIDTH: Pixels = px(180.0);
const KNOB_SIZE: Pixels = px(16.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderKind {
    MenubarOpacity,
    DockIconSize,
    DockMagnification,
    DockOpacity,
    DockGridOpacity,
}

impl SliderKind {
    pub fn min(self) -> i32 {
        match self {
            Self::DockIconSize => 16,
            Self::MenubarOpacity
            | Self::DockMagnification
            | Self::DockOpacity
            | Self::DockGridOpacity => 0,
        }
    }

    pub fn max(self) -> i32 {
        match self {
            Self::MenubarOpacity | Self::DockOpacity | Self::DockGridOpacity => 100,
            Self::DockIconSize | Self::DockMagnification => 128,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::MenubarOpacity => "slider-menubar-opacity",
            Self::DockIconSize => "slider-dock-icon-size",
            Self::DockMagnification => "slider-dock-magnification",
            Self::DockOpacity => "slider-dock-opacity",
            Self::DockGridOpacity => "slider-dock-grid-opacity",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::MenubarOpacity => keys::MENUBAR_OPACITY,
            Self::DockIconSize => keys::DOCK_ICON_SIZE,
            Self::DockMagnification => keys::DOCK_MAGNIFICATION,
            Self::DockOpacity => keys::DOCK_OPACITY,
            Self::DockGridOpacity => keys::DOCK_GRID_OPACITY,
        }
    }

    pub fn value_in(self, settings: &DesktopSettings) -> i32 {
        match self {
            Self::MenubarOpacity => settings.menubar_opacity,
            Self::DockIconSize => settings.dock_icon_size,
            Self::DockMagnification => settings.dock_magnification,
            Self::DockOpacity => settings.dock_opacity,
            Self::DockGridOpacity => settings.dock_grid_opacity,
        }
    }

    pub fn slot_in(self, settings: &mut DesktopSettings) -> &mut i32 {
        match self {
            Self::MenubarOpacity => &mut settings.menubar_opacity,
            Self::DockIconSize => &mut settings.dock_icon_size,
            Self::DockMagnification => &mut settings.dock_magnification,
            Self::DockOpacity => &mut settings.dock_opacity,
            Self::DockGridOpacity => &mut settings.dock_grid_opacity,
        }
    }

    pub fn format_value(self, value: i32) -> String {
        match self {
            Self::MenubarOpacity | Self::DockOpacity | Self::DockGridOpacity => format!("{value}%"),
            Self::DockIconSize => format!("{value} px"),
            Self::DockMagnification => {
                if value <= 0 {
                    "Off".to_owned()
                } else {
                    format!("{value} px")
                }
            }
        }
    }
}

/// Active slider drag state, keeping track bounds and a coalescing live writer.
#[derive(Debug)]
pub struct SliderState {
    pub opacity_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub icon_size_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub mag_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub dock_opacity_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub grid_opacity_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub active: Option<SliderKind>,
    writer: SliderWriter,
}

impl SliderState {
    pub fn new(store: Store) -> Self {
        Self {
            opacity_bounds: Rc::default(),
            icon_size_bounds: Rc::default(),
            mag_bounds: Rc::default(),
            dock_opacity_bounds: Rc::default(),
            grid_opacity_bounds: Rc::default(),
            active: None,
            writer: SliderWriter::new(store),
        }
    }

    pub fn bounds_for(&self, kind: SliderKind) -> &Rc<Cell<Bounds<Pixels>>> {
        match kind {
            SliderKind::MenubarOpacity => &self.opacity_bounds,
            SliderKind::DockIconSize => &self.icon_size_bounds,
            SliderKind::DockMagnification => &self.mag_bounds,
            SliderKind::DockOpacity => &self.dock_opacity_bounds,
            SliderKind::DockGridOpacity => &self.grid_opacity_bounds,
        }
    }

    /// Preserves active-drag or pending slider values over stale monitor reloads.
    pub fn preserve_live(&self, current: &DesktopSettings, fresh: &mut DesktopSettings) {
        for kind in [
            SliderKind::MenubarOpacity,
            SliderKind::DockIconSize,
            SliderKind::DockMagnification,
            SliderKind::DockOpacity,
            SliderKind::DockGridOpacity,
        ] {
            if self.active == Some(kind) {
                *kind.slot_in(fresh) = kind.value_in(current);
            } else if let Some(v) = self.writer.latest(kind.key()) {
                *kind.slot_in(fresh) = v;
            }
        }
    }
}

impl SettingsView {
    pub(super) fn render_slider(
        &self,
        kind: SliderKind,
        value: i32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = self.palette();
        let min = kind.min();
        let max = kind.max();
        let clamped = value.clamp(min, max);
        let frac = (clamped - min) as f32 / (max - min) as f32;
        let filled = (TRACK_WIDTH - KNOB_SIZE) * frac + KNOB_SIZE / 2.0;
        let bounds = self.sliders.bounds_for(kind).clone();
        let is_dragging = self.sliders.active == Some(kind);

        let bar = |width| {
            div()
                .absolute()
                .left_0()
                .top(px(8.0))
                .h(px(4.0))
                .w(width)
                .rounded_full()
        };

        let track = div()
            .id(kind.id())
            .relative()
            .w(TRACK_WIDTH)
            .h(px(20.0))
            .cursor_pointer()
            .child(
                canvas(move |area, _, _| bounds.set(area), |_, (), _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(bar(TRACK_WIDTH).bg(palette.trough))
            .child(bar(filled).bg(palette.accent_bg))
            .child(
                div()
                    .absolute()
                    .left(filled - KNOB_SIZE / 2.0)
                    .top(px(2.0))
                    .size(KNOB_SIZE)
                    .rounded_full()
                    .bg(gpui::white())
                    .border_1()
                    .border_color(palette.card_border)
                    .shadow_sm(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    view.sliders.active = Some(kind);
                    view.update_slider_preview(kind, event.position.x, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| {
                    view.finish_slider_drag(cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| {
                    view.finish_slider_drag(cx);
                }),
            );

        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(track)
            .child(
                div()
                    .w(px(48.0))
                    .text_right()
                    .text_size(px(12.5))
                    .text_color(palette.muted_fg)
                    .child(kind.format_value(clamped)),
            )
            .children(is_dragging.then(|| drag_listener(cx.entity())))
    }

    fn update_slider_preview(&mut self, kind: SliderKind, x: Pixels, cx: &mut Context<Self>) {
        let track = self.sliders.bounds_for(kind).get();
        let val = value_at(x, track, kind.min(), kind.max());
        let slot = kind.slot_in(&mut self.settings);
        if *slot != val {
            *slot = val;
            self.sliders.writer.push(kind.key(), val);
        }
        cx.notify();
    }

    fn on_slider_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(kind) = self.sliders.active else {
            return;
        };
        if event.pressed_button == Some(MouseButton::Left) {
            self.update_slider_preview(kind, event.position.x, cx);
        } else {
            self.finish_slider_drag(cx);
        }
    }

    fn finish_slider_drag(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.sliders.active.take() else {
            return;
        };
        self.sliders
            .writer
            .push(kind.key(), kind.value_in(&self.settings));
        cx.notify();
    }
}

/// Computes the snapped integer slider value for horizontal pointer position `x`.
pub fn value_at(x: Pixels, track: Bounds<Pixels>, min: i32, max: i32) -> i32 {
    let span = track.size.width - KNOB_SIZE;
    if span <= px(0.0) || max <= min {
        return min;
    }
    let along = ((x - track.left() - KNOB_SIZE / 2.0) / span).clamp(0.0, 1.0);
    let raw = min as f32 + along * (max - min) as f32;
    (raw.round() as i32).clamp(min, max)
}

fn drag_listener(view: Entity<SettingsView>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, (), window, _| {
            window.on_mouse_event({
                let view = view.clone();
                move |event: &MouseMoveEvent, phase, _, cx: &mut App| {
                    if phase == DispatchPhase::Capture {
                        view.update(cx, |view, cx| view.on_slider_move(event, cx));
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx: &mut App| {
                if phase == DispatchPhase::Capture {
                    view.update(cx, |view, cx| view.finish_slider_drag(cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn value_at_clamps_and_maps_endpoints() {
        let track = Bounds::new(point(px(100.0), px(0.0)), size(px(180.0), px(20.0)));
        assert_eq!(value_at(px(0.0), track, 0, 100), 0);
        assert_eq!(value_at(px(108.0), track, 0, 100), 0);
        assert_eq!(value_at(px(190.0), track, 0, 100), 50);
        assert_eq!(value_at(px(272.0), track, 0, 100), 100);
        assert_eq!(value_at(px(500.0), track, 0, 100), 100);
    }

    #[test]
    fn magnification_formats_zero_as_off() {
        assert_eq!(SliderKind::DockMagnification.format_value(0), "Off");
        assert_eq!(SliderKind::DockMagnification.format_value(88), "88 px");
        assert_eq!(SliderKind::DockIconSize.format_value(48), "48 px");
        assert_eq!(SliderKind::DockIconSize.min(), 16);
        assert_eq!(SliderKind::DockIconSize.max(), 128);
        assert_eq!(SliderKind::MenubarOpacity.format_value(75), "75%");
    }

    #[test]
    fn each_opacity_is_its_own_and_goes_as_far_as_the_others() {
        let all = [
            (SliderKind::MenubarOpacity, "menubar-opacity", 10),
            (SliderKind::DockOpacity, "dock-opacity", 20),
            (SliderKind::DockGridOpacity, "dock-grid-opacity", 30),
        ];
        let mut s = DesktopSettings::default();
        for (kind, key, value) in all {
            assert_eq!((kind.key(), kind.min(), kind.max()), (key, 0, 100));
            assert_eq!(kind.format_value(55), "55%");
            *kind.slot_in(&mut s) = value;
        }
        for (kind, _, value) in all {
            assert_eq!(kind.value_in(&s), value);
        }
    }
}

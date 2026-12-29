//! The pointer with the left button held, wherever it is, and the window
//! that shows the tile it carries.
use gpui::{DispatchPhase, MouseExitEvent, MouseUpEvent, canvas};

use super::super::carry;
use super::*;

/// The window of the tile being carried.
#[derive(Default)]
pub(super) struct Carrying {
    window: Option<(AnyWindowHandle, Entity<carry::CarryView>)>,
    /// It is on screen: until then the dock draws the icon, cut at its edge.
    pub(super) shown: bool,
    /// Counts the tiles lifted and let go: a window that opens after its
    /// tile was let go is closed as soon as it is up.
    lifts: u64,
}

fn at(p: gpui::Point<Pixels>) -> (f64, f64) {
    (f64::from(p.x), f64::from(p.y))
}

impl DockView {
    pub fn carry_shown(&mut self, cx: &mut Context<Self>) {
        self.carrying.shown = self.dock.carried().is_some();
        cx.notify();
    }

    /// Whether window `id` was the carried tile's; the dock draws it then.
    pub(super) fn carry_closed(&mut self, id: WindowId) -> bool {
        let c = &mut self.carrying;
        let ours = c.window.as_ref().is_some_and(|(w, _)| w.window_id() == id);
        if ours {
            (c.window, c.shown) = (None, false);
        }
        ours
    }

    pub(super) fn lift(&mut self, cx: &mut Context<Self>) {
        self.let_go(cx);
        let (Some(parent), Some(screen), Some(carried)) =
            (self.window, self.dock.screen, self.dock.carried())
        else {
            return;
        };
        let (mine, height, dock) = (self.carrying.lifts, self.dock.height(), cx.weak_entity());
        let task = carry::open(carried, screen, parent.into(), height, dock, cx);
        cx.spawn(async move |this, cx| {
            let any: AnyWindowHandle = match task.await {
                Ok(handle) => handle.into(),
                Err(e) => {
                    log::line(format_args!("could not show the dragged icon: {e:#}"));
                    return;
                }
            };
            let _ = this.update(cx, |d, cx| {
                let view = any.update(cx, |root, _, _| root.downcast::<carry::CarryView>().ok());
                match view.ok().flatten() {
                    Some(view) if d.carrying.lifts == mine => {
                        d.carrying.window = Some((any, view));
                        d.follow_carried(cx);
                    }
                    _ => {
                        let _ = any.update(cx, |_, window, _| window.remove_window());
                    }
                }
            });
        })
        .detach();
    }

    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        self.carrying.lifts += 1;
        self.carrying.shown = false;
        if let Some((window, _)) = self.carrying.window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    }

    fn follow_carried(&mut self, cx: &mut Context<Self>) {
        if let (Some((_, view)), Some(c)) = (&self.carrying.window, self.dock.carried()) {
            view.update(cx, |v, cx| v.follow(c, cx));
        }
    }

    fn act(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<Self>) {
        self.run(effects, Some(window), cx);
        self.follow_carried(cx);
    }

    fn held_move(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = e.pressed_button == Some(MouseButton::Left);
        let effects = self.dock.pointer(at(e.position), held, self.now());
        if !effects.is_empty() || self.dock.carried().is_some() {
            self.act(effects, window, cx);
        }
    }

    fn released(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let effects = self.dock.release(at(e.position), self.now());
        self.act(effects, window, cx);
    }

    /// The compositor took the pointer away, maybe mid-press.
    fn pointer_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let effects = self.dock.cancel(self.now());
        if !effects.is_empty() {
            self.act(effects, window, cx);
        }
    }

    /// Hears the pointer beyond the window too: while a button is held on
    /// it, Wayland keeps sending it every move.
    pub(super) fn pointer_listener(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let entity = cx.entity();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let dock = entity.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        dock.update(cx, |d, cx| d.held_move(e, window, cx));
                    }
                });
                let dock = entity.clone();
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                        dock.update(cx, |d, cx| d.released(e, window, cx));
                    }
                });
                window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        entity.update(cx, |d, cx| d.pointer_lost(window, cx));
                    }
                });
            },
        )
        .size(px(0.))
    }
}

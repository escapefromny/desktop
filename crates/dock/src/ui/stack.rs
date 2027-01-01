//! An open stack: a see-through popup over the whole monitor, so it hears
//! every click, with the fan or the grid drawn in it. It leaves the dock's
//! own strip alone. Clicks outside close it, with its closing animation.
//! What it does is [`View`]'s; this only turns gpui's events into calls.
use std::time::Instant;

use gpui::{
    AnyWindowHandle, App, Context, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ScrollDelta, ScrollEvent, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowKind,
    WindowOptions, div, point, popup::*, prelude::*, px,
};

use super::draw::layer;
use crate::geometry::{grid, rect};
use crate::link::Outbox;
use crate::model::StackRequest;
use crate::stack::glass::Glass;
use crate::stack::grid::GridBody;
use crate::stack::view::{Act, Body, Dragged, View};

mod drag;
#[cfg(test)]
mod tests;

pub struct StackView {
    pub view: View,
    glass: Glass,
    epoch: Instant,
    outbox: Outbox,
    focus: FocusHandle,
    placed: bool,
    drag_payload: Option<Dragged>,
    platform_dragging: bool,
    dismissed: bool,
}

impl std::fmt::Debug for StackView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StackView")
            .field("view", &self.view)
            .finish_non_exhaustive()
    }
}

fn at(p: gpui::Point<gpui::Pixels>) -> (f64, f64) {
    (f64::from(p.x), f64::from(p.y))
}

impl StackView {
    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64() * 1000.0
    }

    /// Does what the view asked for.
    pub fn act(&mut self, acts: Vec<Act>, window: &mut Window, cx: &mut Context<Self>) {
        for act in acts {
            match act {
                Act::Say(message) => self.outbox.send(&message),
                // Clicks go through to the windows behind while it goes.
                Act::Closing => window.set_input_region(Some(&[])),
                Act::Drag(dragged) => {
                    self.drag_payload = Some(dragged);
                    // Not `defer_in`: that would update this view throughout.
                    let view = cx.entity();
                    window.defer(cx, move |window, cx| Self::promote_drag(&view, window, cx));
                }
                Act::Build { ticket, page, back } => {
                    let (tile, screen, glass) = (self.view.tile, self.view.screen, self.glass);
                    let build = cx.background_executor().spawn(async move {
                        GridBody::build(&page, back, tile, &screen).inked(&glass)
                    });
                    cx.spawn(async move |this, cx| {
                        let body = build.await;
                        let _ = this.update(cx, |s, cx| {
                            s.view.show(ticket, body);
                            cx.notify();
                        });
                    })
                    .detach();
                }
            }
        }
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let acts = self.view.close(self.now());
        self.act(acts, window, cx);
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let acts = self.view.key(e.keystroke.key.as_str(), self.now());
        self.act(acts, window, cx);
    }

    fn press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let acts = self
            .view
            .press(at(e.position), e.button == MouseButton::Left, self.now());
        self.act(acts, window, cx);
    }

    fn release(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let acts = self.view.release(at(e.position), self.now());
        self.act(acts, window, cx);
    }

    fn moved(
        &mut self,
        p: (f64, f64),
        left_down: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let acts = self.view.drag(p, left_down, self.now());
        let hot = self.view.moved(p);
        if !acts.is_empty() {
            self.act(acts, window, cx);
        } else if hot {
            cx.notify();
        }
    }

    fn scroll(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        let by = match e.delta {
            ScrollDelta::Pixels(d) => f64::from(d.y),
            ScrollDelta::Lines(d) => f64::from(d.y) * grid::PITCH / 3.0,
        };
        self.view.scroll(by, at(e.position));
        cx.notify();
    }
}

impl Render for StackView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = &mut self.view;
        if !self.placed {
            self.placed = true;
            let ([x, y, w, h], s) = (view.strip, view.screen);
            let around = [
                rect(0.0, 0.0, s.width, y),
                rect(0.0, y, x, h),
                rect(x + w, y, s.width - x - w, h),
            ];
            window.set_input_region(Some(&around));
        }
        let now = self.epoch.elapsed().as_secs_f64() * 1000.0;
        let done = view.done(now);
        let hide = self.dismissed || (done && view.closing());
        if hide && !self.platform_dragging {
            window.remove_window();
        } else if !done && !self.dismissed {
            window.request_animation_frame();
        }
        let (p, opacity) = view.progress(now);
        let (back, front, opacity) = if hide {
            (vec![], vec![], 0.0)
        } else {
            match view.body() {
                Body::Fan(f) => {
                    let look = view.look(now);
                    let (labels, icons) = f.ops(p, look, view.hot, &self.glass);
                    (labels, icons, look.icon.1)
                }
                Body::Grid(g) => (vec![], g.ops(p, view.hot, &self.glass), opacity),
            }
        };
        if !view.started() {
            // Time starts once the pictures are up, so the motion is whole.
            cx.on_next_frame(window, |s, _, cx| {
                let now = s.now();
                s.view.start(now);
                cx.notify();
            });
        }
        let drag_end = self.drag_end_listener(cx);
        let root = div()
            .id("stack")
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, e, window, cx| s.key(e, window, cx)))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, window, cx| {
                s.moved(
                    at(e.position),
                    e.pressed_button == Some(MouseButton::Left),
                    window,
                    cx,
                );
            }))
            .on_any_mouse_down(cx.listener(|s, e, window, cx| s.press(e, window, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, e, window, cx| s.release(e, window, cx)),
            )
            .on_scroll(cx.listener(|s, e, _, cx| s.scroll(e, cx)))
            .child(drag_end)
            .child(layer(back))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .opacity(opacity as f32)
                    .child(layer(front)),
            );
        self.with_file_drag(root, cx)
    }
}

/// Opens `request`'s view with its first `body`, in `glass`, over the dock window
/// `parent`, with the dock's height `dock_height`.
pub fn open(
    request: StackRequest,
    body: Body,
    glass: Glass,
    parent: AnyWindowHandle,
    dock_height: f64,
    outbox: Outbox,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<StackView>>> {
    let StackRequest {
        page,
        screen,
        tile,
        strip,
    } = request;
    let options = WindowOptions {
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(rect(
            0.0,
            0.0,
            screen.width,
            screen.height,
        ))),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        kind: WindowKind::AnchoredPopup(PopupOptions {
            parent,
            // Up and right from the dock window's bottom left corner, which
            // is the monitor's.
            anchor_rect: rect(0.0, 0.0, screen.width, dock_height),
            anchor: PopupAnchor::BottomLeft,
            gravity: PopupGravity::TopRight,
            constraint_adjustment: PopupConstraintAdjustment::empty(),
            offset: point(px(0.), px(0.)),
            grab: true,
        }),
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let view = View::new(page, body, screen, tile, strip);
        cx.new(|_| StackView {
            view,
            glass,
            epoch: Instant::now(),
            outbox,
            focus,
            placed: false,
            drag_payload: None,
            platform_dragging: false,
            dismissed: false,
        })
    })
}

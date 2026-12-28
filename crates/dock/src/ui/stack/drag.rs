//! Outbound Wayland file drag from an open folder stack: promotes GPUI's
//! internal drag to a native `wl_data_device` drag immediately (since the
//! stack popup spans the whole monitor) and keeps the window alive with an
//! empty input region until `FileDropEvent::Ended` arrives.
use gpui::{
    AppContext, Context, DispatchPhase, DragMoveEvent, Empty, ExternalDragPayload, FileDragPaths,
    FileDropEvent, InputEvent, InteractiveElement, IntoElement, Modifiers, MouseButton,
    MouseMoveEvent, Stateful, StatefulInteractiveElement, Styled, Window, canvas, point, px,
};

use super::{StackView, at};

#[derive(Clone, Copy)]
pub(super) struct StackDrag;

impl StackView {
    pub fn dragging(&self) -> bool {
        self.platform_dragging || self.drag_payload.is_some()
    }

    pub fn dismiss_after_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed = true;
        self.close(window, cx);
    }

    pub(super) fn promote_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_active_drag() {
            self.drag_payload = None;
            if self.dismissed {
                window.remove_window();
            }
            return;
        }
        window.dispatch_event(
            MouseMoveEvent {
                position: point(px(-1.0), px(-1.0)),
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            }
            .to_platform_input(),
            cx,
        );
        if cx.has_active_drag() {
            cx.stop_active_drag(window);
            self.drag_payload = None;
            if self.dismissed {
                window.remove_window();
            }
        } else {
            self.platform_dragging = true;
        }
    }

    pub(super) fn drag_end_listener(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let entity = cx.entity();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let entity = entity.clone();
                window.on_mouse_event(move |e: &FileDropEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && matches!(e, FileDropEvent::Ended) {
                        entity.update(cx, |s, cx| {
                            s.platform_dragging = false;
                            if s.dismissed || (s.view.closing() && s.view.done(s.now())) {
                                window.remove_window();
                            } else {
                                cx.notify();
                            }
                        });
                    }
                });
            },
        )
        .size(px(0.))
    }

    pub(super) fn with_file_drag(
        &self,
        root: Stateful<gpui::Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        if self.view.page().apps {
            return root;
        }
        let on_start = cx.entity();
        let on_payload = cx.entity();
        root.on_drag(StackDrag, move |_, _, window, cx| {
            let p = at(window.mouse_position());
            on_start.update(cx, |s, cx| s.moved(p, true, window, cx));
            cx.new(|_| Empty)
        })
        .on_drag_move(cx.listener(|s, e: &DragMoveEvent<StackDrag>, window, cx| {
            s.moved(
                at(e.event.position),
                e.event.pressed_button == Some(MouseButton::Left),
                window,
                cx,
            );
        }))
        .external_drag_payload(move |_: &StackDrag, _, cx| {
            let (path, directory) = on_payload.update(cx, |s, _| s.drag_payload.take())?;
            Some(ExternalDragPayload::Files(FileDragPaths::new([(
                path, directory,
            )])))
        })
    }
}

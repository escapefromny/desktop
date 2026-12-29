//! Outbound Wayland file drag from an open folder stack: promotes GPUI's
//! internal drag to a native `wl_data_device` drag immediately (since the
//! stack popup spans the whole monitor) and keeps the window alive with an
//! empty input region until `FileDropEvent::Ended` arrives.
use gpui::{
    App, AppContext, Context, DispatchPhase, DragImage, DragMoveEvent, Empty, Entity,
    ExternalDragPayload, FileDragPaths, FileDropEvent, InputEvent, InteractiveElement, IntoElement,
    Modifiers, MouseButton, MouseMoveEvent, Stateful, StatefulInteractiveElement, Styled, Window,
    canvas, point, px, size,
};

use super::{StackView, at};
use crate::stack::view::Dragged;

#[derive(Clone, Copy)]
pub(super) struct StackDrag;

/// What the platform drags: the file, with its icon centred under the
/// pointer.
pub(super) fn files(dragged: Dragged) -> FileDragPaths {
    let Dragged {
        path,
        directory,
        icon,
    } = dragged;
    let files = FileDragPaths::new([(path, directory)]);
    match icon {
        Some((image, side)) => {
            let side = px(side as f32);
            files.with_image(DragImage::new(image, size(side, side)))
        }
        None => files,
    }
}

impl StackView {
    pub fn dragging(&self) -> bool {
        self.platform_dragging || self.drag_payload.is_some()
    }

    pub fn dismiss_after_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed = true;
        self.close(window, cx);
    }

    /// Hands gpui's active drag to the platform. Takes the view's handle and
    /// not the view: the event's listeners update it, and gpui panics if it
    /// is being updated already.
    pub(super) fn promote_drag(view: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let had_drag = cx.has_active_drag();
        if had_drag {
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(-1.0), px(-1.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
        }
        // The platform took it if gpui no longer has it.
        let refused = cx.stop_active_drag(window);
        view.update(cx, |s, _| {
            s.platform_dragging = had_drag && !refused;
            if !s.platform_dragging {
                s.drag_payload = None;
                if s.dismissed {
                    window.remove_window();
                }
            }
        });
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
            let dragged = on_payload.update(cx, |s, _| s.drag_payload.take())?;
            Some(ExternalDragPayload::Files(files(dragged)))
        })
    }
}

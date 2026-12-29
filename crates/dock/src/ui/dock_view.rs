//! The dock's window and what it opens. What the dock does is
//! [`Dock`]'s; this turns gpui's events into calls and carries out the
//! [`Effect`]s, keeping at most one popup (a menu or a stack's view).
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyWindowHandle, App, Context, Entity, ExternalPaths, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Task, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowHandle, WindowId, WindowOptions, div, prelude::*, px, size,
};

use super::stack::StackView;
use super::{EXIT_FAILURE, menu, paint, stack};
use crate::geometry::rect;
use crate::link::{Event, Outbox};
use crate::log;
use crate::model::{Dock, Effect, Popup, StackRequest};
use crate::stack::view::first_body;

/// The popup that is open.
enum Open {
    Menu(AnyWindowHandle),
    View(AnyWindowHandle, Entity<StackView>),
}

impl Open {
    fn window(&self) -> AnyWindowHandle {
        match self {
            Open::Menu(w) | Open::View(w, _) => *w,
        }
    }
}

pub struct DockView {
    pub dock: Dock,
    epoch: Instant,
    outbox: Outbox,
    pub window: Option<WindowHandle<DockView>>,
    region: Option<gpui::Bounds<Pixels>>,
    popup: Option<Open>,
    /// Counts the popups asked for: one that opens after another was asked
    /// for, or after a dismissal, is closed as soon as it is up.
    asked: u64,
    carrying: carrying::Carrying,
    exit: Rc<Cell<Option<u8>>>,
}

impl std::fmt::Debug for DockView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockView")
            .field("dock", &self.dock)
            .finish_non_exhaustive()
    }
}

/// Sets the exit status unless one is set, and stops.
pub fn quit(exit: &Cell<Option<u8>>, code: u8, cx: &App) {
    if exit.get().is_none() {
        exit.set(Some(code));
    }
    cx.quit();
}

mod carrying;
mod popups;
mod render;
#[cfg(test)]
mod tests;

impl DockView {
    pub fn new(outbox: Outbox, exit: Rc<Cell<Option<u8>>>, epoch: Instant) -> DockView {
        DockView {
            dock: Dock::default(),
            epoch,
            outbox,
            window: None,
            region: None,
            popup: None,
            asked: 0,
            carrying: carrying::Carrying::default(),
            exit,
        }
    }

    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64() * 1000.0
    }

    pub fn hear(&mut self, event: Event, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let effects = self.dock.hear(event, self.now());
        self.run(effects, window, cx);
    }

    fn popup_state(&self, cx: &App) -> Popup {
        match &self.popup {
            None => Popup::None,
            Some(Open::Menu(_)) => Popup::Menu,
            Some(Open::View(_, v)) => Popup::View {
                closing: v.read(cx).view.closing(),
            },
        }
    }

    /// A window has gone: the dock's own, or the popup.
    pub fn closed(&mut self, id: WindowId, cx: &mut Context<Self>) {
        if self.window.is_some_and(|w| w.window_id() == id) {
            log::line("the dock window was closed");
            quit(&self.exit, EXIT_FAILURE, cx);
        } else if self.carry_closed(id) {
            cx.notify();
        } else if self
            .popup
            .as_ref()
            .is_some_and(|p| p.window().window_id() == id)
        {
            self.popup = None;
            cx.notify();
        }
    }

    fn run(
        &mut self,
        effects: Vec<Effect>,
        mut window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        for effect in effects {
            match effect {
                Effect::Say(message) => self.outbox.send(&message),
                Effect::Show => self.show(cx),
                Effect::Resize => {
                    if let Some(window) = window.as_deref_mut() {
                        window.resize(size(
                            px(self.dock.width() as f32),
                            px(self.dock.height() as f32),
                        ));
                    }
                }
                Effect::Dismiss => self.dismiss(cx),
                Effect::CloseView => self.in_view(cx, |s, window, cx| s.close(window, cx)),
                Effect::Subfolder(page) => self.in_view(cx, move |s, window, cx| {
                    let acts = s.view.arrived(page);
                    s.act(acts, window, cx);
                }),
                Effect::OpenMenu {
                    key,
                    entries,
                    anchor,
                } => {
                    let (Some(window), Some(parent)) = (window.as_deref(), self.window) else {
                        continue;
                    };
                    self.dismiss(cx);
                    let task = menu::open(
                        key,
                        entries,
                        anchor,
                        window,
                        parent.into(),
                        self.outbox.clone(),
                        cx,
                    );
                    self.track(
                        Task::ready(Some(task)),
                        |h, _| Some(Open::Menu(h.into())),
                        cx,
                    );
                }
                Effect::OpenStack(request) => self.open_stack(request, cx),
                Effect::Lift => self.lift(cx),
                Effect::Land => self.let_go(cx),
                Effect::Quit(code) => quit(&self.exit, code, cx),
            }
        }
        cx.notify();
    }

    fn show(&mut self, cx: &mut Context<Self>) {
        log::step(log::Step::Show);
        let dock = cx.entity();
        let options = WindowOptions {
            titlebar: None,
            window_bounds: Some(WindowBounds::Windowed(rect(
                0.0,
                0.0,
                self.dock.width(),
                self.dock.height(),
            ))),
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            is_resizable: false,
            focus: false,
            app_id: Some("com.escapefromny.dock".into()),
            ..Default::default()
        };
        let epoch = self.epoch;
        let task = cx.open_window(options, move |window, _| {
            window.on_next_frame(move |_, _| {
                log::debug(format_args!(
                    "first frame {:.0} ms after start",
                    epoch.elapsed().as_secs_f64() * 1000.0
                ));
            });
            dock
        });
        let exit = self.exit.clone();
        cx.spawn(async move |this, cx| match task.await {
            Ok(handle) => {
                log::step(log::Step::Window);
                let _ = this.update(cx, |d, _| d.window = Some(handle));
                // A resize said while it opened.
                let _ = handle.update(cx, |d, window, _| {
                    window.resize(size(px(d.dock.width() as f32), px(d.dock.height() as f32)));
                });
            }
            Err(e) => {
                log::line(format_args!("could not open the dock window: {e:#}"));
                cx.update(|cx| quit(&exit, EXIT_FAILURE, cx));
            }
        })
        .detach();
    }
}

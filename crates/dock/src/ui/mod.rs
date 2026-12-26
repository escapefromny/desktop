//! The windows: gpui's side of the program, kept thin. The dock window
//! ([`dock_view`]), its menus ([`menu`]) and stacks ([`stack`]) turn gpui's
//! events into calls on the model and carry out what it says.
mod dock_view;
mod draw;
mod menu;
mod paint;
mod stack;

use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use async_channel::Receiver;
use gpui::{App, AppContext, QuitMode};

use crate::exit::{FAILURE, NO_DISPLAY};
use crate::link::{Event, Outbox};
use crate::log::{self, Step};
use dock_view::{DockView, quit};

const EXIT_FAILURE: u8 = FAILURE;

/// gpui has connected to the display and handed over.
static LAUNCHED: AtomicBool = AtomicBool::new(false);

/// gpui panics when it cannot connect; that, and any later panic, is one
/// line on stderr rather than a backtrace.
fn quiet_panics() {
    panic::set_hook(Box::new(|info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let message = message.replace('\n', " ");
        if LAUNCHED.load(Ordering::SeqCst) {
            let at = info
                .location()
                .map(|l| format!(" at {}:{}", l.file(), l.line()))
                .unwrap_or_default();
            log::line(format_args!("internal error{at}: {message}"));
        } else {
            log::line(format_args!("could not connect to the display: {message}"));
        }
    }));
}

/// Runs the windows until stdin ends or the display goes; the exit status.
pub fn run(inbox: Receiver<Event>, outbox: Outbox, epoch: Instant) -> u8 {
    quiet_panics();
    let exit = Rc::new(Cell::new(None));
    let status = exit.clone();
    let ran = panic::catch_unwind(AssertUnwindSafe(move || {
        log::step(Step::Gpui);
        application().run(move |cx| {
            LAUNCHED.store(true, Ordering::SeqCst);
            log::step(Step::Launched);
            start(cx, inbox, outbox, status, epoch);
        });
    }));
    match (ran, LAUNCHED.load(Ordering::SeqCst), exit.get()) {
        (Err(_), false, _) => NO_DISPLAY,
        (Err(_), true, _) => FAILURE,
        (Ok(()), _, Some(code)) => code,
        // The event loop stopped without anyone asking: the compositor
        // went away.
        (Ok(()), _, None) => {
            log::line("lost the display");
            NO_DISPLAY
        }
    }
}

#[cfg(target_os = "linux")]
fn application() -> gpui::Application {
    // Wayland only: without it gpui would fall back to drawing nothing.
    gpui_platform::linux(gpui::WindowingModes::WAYLAND)
}

#[cfg(not(target_os = "linux"))]
fn application() -> gpui::Application {
    gpui_platform::application()
}

fn start(
    cx: &mut App,
    inbox: Receiver<Event>,
    outbox: Outbox,
    exit: Rc<Cell<Option<u8>>>,
    epoch: Instant,
) {
    cx.set_quit_mode(QuitMode::Explicit);
    let dock = cx.new(|_| DockView::new(outbox, exit.clone(), epoch));
    let watched = dock.clone();
    // Called inside the update that removed the window, which may be the
    // dock's own: deferred, so the dock is never updated twice at once.
    cx.on_window_closed(move |cx, id| {
        let dock = watched.clone();
        cx.defer(move |cx| dock.update(cx, |d, cx| d.closed(id, cx)));
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Ok(event) = inbox.recv().await {
            let heard = match dock.read_with(cx, |d, _| d.window) {
                Some(window) => window
                    .update(cx, |d, window, cx| d.hear(event, Some(window), cx))
                    .is_ok(),
                None => {
                    dock.update(cx, |d, cx| d.hear(event, None, cx));
                    true
                }
            };
            if !heard {
                break;
            }
        }
        // The reader is gone without saying stdin ended: only a bug does
        // that. (After stdin ended the status is set already.)
        cx.update(|cx| quit(&exit, FAILURE, cx));
    })
    .detach();
}

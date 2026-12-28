//! How the program's end treats gpui, without a display.
use std::rc::Weak;

use gpui::Global;

use super::*;

/// Notes, as it is dropped, whether the platform is still there. gpui drops
/// an app's globals after its windows, so a platform that outlives this
/// outlived every window too.
struct Probe {
    platform: Weak<dyn Platform>,
    alive: Rc<Cell<Option<bool>>>,
}

impl Global for Probe {}

impl Drop for Probe {
    fn drop(&mut self) {
        self.alive.set(Some(self.platform.upgrade().is_some()));
    }
}

/// The platform holds the Wayland connection, and a window's swapchain
/// writes to it as it goes: the driver segfaults if it went first.
#[test]
fn a_panic_drops_the_platform_after_the_windows() {
    let alive = Rc::new(Cell::new(None));
    let seen = alive.clone();
    let platform = gpui_platform_linux::current_platform(true);
    let probe = Probe {
        platform: Rc::downgrade(&platform),
        alive: seen,
    };
    let ran = run_on(
        move || platform,
        move |cx| {
            cx.set_global(probe);
            panic!("a bug");
        },
    );
    assert!(ran.is_err(), "the panic is caught");
    assert_eq!(alive.get(), Some(true), "the platform outlives the app");
}

//! `com.escapefromny.snake.Windows`: hauk (crates/hauk), in GNOME Shell,
//! says which window has its menu where. The windows' numbers are the
//! shell's own, those FocusChanged gives, so nothing is guessed as it is
//! for a menu known by its process alone (`registrar`).

use std::collections::HashMap;
use std::sync::Mutex;

use zbus::interface;
use zbus::names::BusName;
use zbus::zvariant::OwnedObjectPath;

use crate::daemon::late_reads::{emit_menus_changed, settled};
use crate::state::{MenuSource, Registration, State};

/// The menus by window.
#[derive(Debug, Default)]
pub(crate) struct WindowMenus(Mutex<HashMap<u32, Registration>>);

impl WindowMenus {
    pub(crate) fn get(&self, window: u32) -> Option<Registration> {
        self.0.lock().unwrap().get(&window).cloned()
    }

    /// Sets the menu of `window`, or that it has none, and gives the one it
    /// had.
    fn set(&self, window: u32, menu: Option<Registration>) -> Option<Registration> {
        let mut all = self.0.lock().unwrap();
        match menu {
            Some(menu) => all.insert(window, menu),
            None => all.remove(&window),
        }
    }
}

/// The app's words, as hauk passed them on: None unless they are an address.
fn registration(service: &str, path: &str) -> Option<Registration> {
    let menu_object_path = OwnedObjectPath::try_from(path).ok()?;
    BusName::try_from(service).ok()?;
    Some(Registration { sender: service.into(), menu_object_path })
}

fn source(r: Registration) -> MenuSource {
    MenuSource::Dbusmenu { sender: r.sender, object_path: r.menu_object_path }
}

pub(crate) struct Windows {
    pub(crate) state: State,
}

/// One call after the other (`spawn = false`): the last word on a window
/// counts.
#[interface(name = "com.escapefromny.snake.Windows", spawn = false)]
impl Windows {
    /// Window `window` has its menu at `path` of `service`; with both empty
    /// (or no address), it has none any more.
    async fn set_window_menu(&self, window: u32, service: String, path: String) {
        println!("[windows] window {window} has its menu at {service:?} {path:?}");
        let now = registration(&service, &path);
        let before = self.state.window_menus.set(window, now.clone());
        let state = self.state.clone();
        self.state.tokio_handle.spawn(async move { refresh(&state, window, before, now).await });
    }
}

/// Has the bar read again if it is of `window` and shows something else.
async fn refresh(state: &State, window: u32, before: Option<Registration>, now: Option<Registration>) {
    let (_, focus) = settled(state).await;
    let shows = |r: Registration| {
        let menu = source(r);
        focus.source == menu || focus.empty_export == menu
    };
    let stale = match now {
        Some(now) => !shows(now),
        None => before.is_some_and(shows),
    };
    if focus.window_id == window && stale {
        println!("  it has the focus: emitting MenusChanged");
        emit_menus_changed(state).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_an_address_and_nothing_else() {
        let r = registration(":1.20", "/com/canonical/menu/3").unwrap();
        assert_eq!((r.sender.as_str(), r.menu_object_path.as_str()), (":1.20", "/com/canonical/menu/3"));
        assert!(registration("org.example.App", "/MenuBar/1").is_some());
        for (service, path) in [("", ""), (":1.20", ""), ("", "/a"), (":1.20", "a"), ("not a name", "/a"), (":1.20", "/a/")] {
            assert!(registration(service, path).is_none(), "{service} {path}");
        }
    }
}

//! The `names.json` overrides as snake's `DisplayNames` property (B1-17),
//! so the extension's placeholder can name an app as snake will.
//!
//! The map is what `config::curated::display_names` reads, the same reader
//! the app name on FocusChanged uses. snake watches no files: the map is
//! read again on every FocusChanged (which reads `names.json` anyway for
//! the app's name), and a map that differs from the one held is stored and
//! announced with PropertiesChanged. A `names.json` that cannot be used is
//! logged when it is first seen or its error changes, not on every focus.

use std::collections::BTreeMap;
use std::sync::Mutex;

use zbus::object_server::SignalEmitter;

use crate::config::curated::{read_display_names, LoadError, MenuDirs};

use super::Daemon;

/// The object path the daemon interface is served at.
const PATH: &str = "/com/escapefromny/snake";

/// The `names.json` overrides as last read: app id (lowercased) → name,
/// and the files that could not be used then.
#[derive(Debug, Default)]
pub(crate) struct DisplayNames(Mutex<Held>);

#[derive(Debug, Default)]
struct Held {
    names: BTreeMap<String, String>,
    errors: Vec<LoadError>,
}

impl DisplayNames {
    /// The overrides in `dirs` now; files that cannot be used are logged.
    pub(crate) fn read(dirs: &MenuDirs) -> Self {
        let held = DisplayNames::default();
        held.refresh(dirs);
        held
    }

    /// The overrides as last read.
    pub(crate) fn get(&self) -> BTreeMap<String, String> {
        self.0.lock().unwrap().names.clone()
    }

    /// The files that could not be used, as last read.
    #[cfg(test)]
    pub(crate) fn errors(&self) -> Vec<LoadError> {
        self.0.lock().unwrap().errors.clone()
    }

    /// Reads the overrides in `dirs` again and keeps them. True if they
    /// differ from the ones held. Files that cannot be used are logged
    /// when they differ from the ones held.
    pub(crate) fn refresh(&self, dirs: &MenuDirs) -> bool {
        let (names, errors) = read_display_names(dirs);
        let mut held = self.0.lock().unwrap();
        if held.errors != errors {
            for e in &errors {
                eprintln!("  [names] skipped: {e}");
            }
            held.errors = errors;
        }
        if held.names == names {
            return false;
        }
        held.names = names;
        true
    }
}

impl Daemon {
    /// Reads the overrides in `dirs` again; if they changed, emits
    /// PropertiesChanged for `DisplayNames` with the new map.
    pub(super) async fn refresh_display_names(&self, dirs: &MenuDirs) {
        if !self.state.display_names.refresh(dirs) {
            return;
        }
        println!("  [names] names.json changed: DisplayNames updated");
        let conn = self
            .state
            .daemon_conn
            .lock()
            .await
            .clone()
            .unwrap_or(self.state.conn.clone());
        match SignalEmitter::new(&conn, PATH) {
            Ok(emitter) => {
                if let Err(e) = self.display_names_changed(&emitter).await {
                    eprintln!("  [names] PropertiesChanged failed: {e}");
                }
            }
            Err(e) => eprintln!("  [names] SignalEmitter failed: {e}"),
        }
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;

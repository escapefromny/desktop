//! Finding an app's curated menu: the user's directory first, then the
//! shipped one. A user file wins whole: nothing of the shipped file for the
//! same app is merged in. A user file that cannot be used (malformed,
//! unreadable) is reported and skipped, so the shipped menu still shows.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{load, Curated, LoadError};
use crate::config::display_name::load_names;
use crate::config::resolve::find_config_by_candidates;

/// Where shipped curated menus are expected. Nothing installs them there
/// yet (a packaging decision); see FORMAT.md in the configs repo.
pub(crate) const SHIPPED_MENUS_DIR: &str = "/usr/share/escapefromny/menus";

/// The directories curated menus and `names.json` are read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MenuDirs {
    /// The user's (`~/.config/escapefromny/menus/`), read first.
    pub(crate) user: Option<PathBuf>,
    /// The shipped ones (`/usr/share/escapefromny/menus/`).
    pub(crate) shipped: Option<PathBuf>,
}

impl MenuDirs {
    /// The standard places: the user's under `$HOME`, the shipped one.
    pub(crate) fn standard() -> Self {
        MenuDirs {
            user: crate::paths::config_menus_dir(),
            shipped: Some(PathBuf::from(SHIPPED_MENUS_DIR)),
        }
    }

    /// The standard places, the shipped one overridden by
    /// `SNAKE_SHIPPED_MENUS_DIR` when it is set (packaging, and the tests).
    pub(crate) fn from_env() -> Self {
        let mut dirs = MenuDirs::standard();
        if let Some(dir) = std::env::var_os("SNAKE_SHIPPED_MENUS_DIR").filter(|d| !d.is_empty()) {
            dirs.shipped = Some(PathBuf::from(dir));
        }
        dirs
    }

    /// The directories in the order they are searched.
    fn in_order(&self) -> impl Iterator<Item = &PathBuf> {
        self.user.iter().chain(self.shipped.iter())
    }
}

/// The outcome of a lookup: the menu that won, if any, and every file that
/// matched the app but could not be used (to be logged by the caller).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Lookup {
    pub(crate) curated: Option<Curated>,
    pub(crate) errors: Vec<LoadError>,
}

/// The curated menu for an app. In each directory, user first, the file is
/// matched as before: full app id, its last dotted segment, then the
/// display name, case-insensitively. The first usable file wins.
pub(crate) fn find_curated(app_id: &str, display_name: Option<&str>, dirs: &MenuDirs) -> Lookup {
    let mut lookup = Lookup::default();
    for dir in dirs.in_order() {
        let Some(path) = find_config_by_candidates(app_id, display_name, dir) else {
            continue;
        };
        match load(&path) {
            Ok(Some(curated)) => {
                lookup.curated = Some(curated);
                break;
            }
            // A legacy file with no menus: as if it were not there.
            Ok(None) => {}
            Err(e) => lookup.errors.push(e),
        }
    }
    lookup
}

/// Every `names.json` entry, keyed by the app id lowercased (ids match
/// case-insensitively): the user's entries, then the shipped ones for ids
/// the user does not name. A missing file, or an unversioned one that does
/// not parse, names nothing. Two keys of one unversioned file that differ
/// only in case: the first in byte order wins.
pub(crate) fn display_names(dirs: &MenuDirs) -> BTreeMap<String, String> {
    read_display_names(dirs).0
}

/// [`display_names`], and every `names.json` that could not be used (a
/// format 1 file with an error, or an unknown format): such a file names
/// nothing, and the other directory's still counts.
pub(crate) fn read_display_names(dirs: &MenuDirs) -> (BTreeMap<String, String>, Vec<LoadError>) {
    let mut merged = BTreeMap::new();
    let mut errors = Vec::new();
    for dir in dirs.in_order() {
        let names = match load_names(dir) {
            Ok(Some(names)) => names,
            Ok(None) => continue,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        let mut entries: Vec<_> = names.into_iter().collect();
        entries.sort();
        for (id, name) in entries {
            merged.entry(id.to_lowercase()).or_insert(name);
        }
    }
    (merged, errors)
}

/// The app's display name from `names.json`: the user's entry, else the
/// shipped one. A file that cannot be used counts as having no entry.
pub(crate) fn find_display_name(app_id: &str, dirs: &MenuDirs) -> Option<String> {
    display_names(dirs).remove(&app_id.to_lowercase())
}

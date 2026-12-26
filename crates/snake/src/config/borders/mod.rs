//! Border configs: per-app overrides of the extension's window border
//! settings (`borders/FORMAT.md` in the configs repo).
//!
//! Lookup, like curated menus and accelerator tables: the user's directory
//! (`~/.config/escapefromny/borders/`), then the shipped one
//! (`/usr/share/escapefromny/borders/`). In each, the file is matched as
//! curated menus are (full app id, its last dotted segment, then the
//! display name from `names.json`, case-insensitively). The first file
//! that has an entry for the window wins, whole: nothing is merged across
//! files, and a file of yours without an entry for this window does not
//! hide a shipped one that has it. A file that cannot be used is reported
//! and skipped.

mod format;

use std::path::{Path, PathBuf};

use super::curated::{find_display_name, LoadError, MenuDirs};
use super::resolve::find_config_by_candidates;

#[cfg(test)]
pub(crate) use format::BORDERS_FORMAT;
pub(crate) use format::{parse, BorderFile};

/// Where shipped border configs are expected.
pub(crate) const SHIPPED_BORDERS_DIR: &str = "/usr/share/escapefromny/borders";
/// Overrides the shipped borders directory (packaging, and the tests).
pub(crate) const SHIPPED_ENV: &str = "SNAKE_SHIPPED_BORDERS_DIR";

/// The directories border configs are read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct BorderDirs {
    /// The user's (`~/.config/escapefromny/borders/`), read first.
    pub(crate) user: Option<PathBuf>,
    /// The shipped one ([`SHIPPED_BORDERS_DIR`], or [`SHIPPED_ENV`] when
    /// set and not empty).
    pub(crate) shipped: Option<PathBuf>,
}

impl BorderDirs {
    pub(crate) fn standard() -> Self {
        BorderDirs::with_shipped_env(std::env::var_os(SHIPPED_ENV))
    }

    /// The standard places, given [`SHIPPED_ENV`]'s value.
    pub(crate) fn with_shipped_env(value: Option<std::ffi::OsString>) -> Self {
        let shipped = value.filter(|d| !d.is_empty()).map(PathBuf::from);
        BorderDirs {
            user: crate::paths::config_borders_dir(),
            shipped: Some(shipped.unwrap_or_else(|| PathBuf::from(SHIPPED_BORDERS_DIR))),
        }
    }

    fn in_order(&self) -> impl Iterator<Item = &PathBuf> {
        self.user.iter().chain(self.shipped.iter())
    }
}

/// The outcome of a lookup.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Found {
    /// The file that won and the window's settings from it.
    pub(crate) settings: Option<(PathBuf, serde_json::Map<String, serde_json::Value>)>,
    /// Files for the app that could not be used.
    pub(crate) errors: Vec<LoadError>,
}

impl Found {
    /// The settings as the JSON object the extension reads; `{}` (use the
    /// preferences) when no file has an entry for the window.
    pub(crate) fn to_json(&self) -> String {
        match &self.settings {
            Some((_, s)) => serde_json::to_string(s).unwrap_or_else(|_| "{}".into()),
            None => "{}".into(),
        }
    }
}

/// Reads and parses the border config at `path` (see [`parse`]); an
/// unreadable file counts as no file, as before.
pub(crate) fn load(path: &Path) -> Result<Option<BorderFile>, LoadError> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text, path),
        Err(_) => Ok(None),
    }
}

/// The border settings for a window, from the first directory whose file
/// for the app has an entry for it.
pub(crate) fn find_border(
    app_id: &str,
    wm_class: &str,
    display_name: Option<&str>,
    dirs: &BorderDirs,
) -> Found {
    let mut found = Found::default();
    for dir in dirs.in_order() {
        let Some(path) = find_config_by_candidates(app_id, display_name, dir) else {
            continue;
        };
        match load(&path) {
            Ok(Some(file)) => {
                if let Some(settings) = file.settings(app_id, wm_class) {
                    found.settings = Some((path, settings));
                    break;
                }
            }
            Ok(None) => {}
            Err(e) => found.errors.push(e),
        }
    }
    found
}

/// What `GetBorderConfig` answers for a window: the display name from
/// `names.json` (the user's, then the shipped one) for the file lookup,
/// then [`find_border`]. Files that cannot be used are logged.
pub(crate) fn border_config(
    app_id: &str,
    wm_class: &str,
    menus: &MenuDirs,
    borders: &BorderDirs,
) -> Found {
    let display_name = find_display_name(app_id, menus);
    let found = find_border(app_id, wm_class, display_name.as_deref(), borders);
    for e in &found.errors {
        eprintln!("  [borders] skipped: {e}");
    }
    found
}

/// The merged settings of `app_id`/`wm_class` from `config_dir` alone, as
/// JSON; None when the directory has no entry for the window.
#[cfg(test)]
pub fn resolve_border_config(
    app_id: &str,
    wm_class: &str,
    display_name: Option<&str>,
    config_dir: &Path,
) -> Option<String> {
    let dirs = BorderDirs {
        user: Some(config_dir.to_path_buf()),
        shipped: None,
    };
    let found = find_border(app_id, wm_class, display_name, &dirs);
    found.settings.is_some().then(|| found.to_json())
}

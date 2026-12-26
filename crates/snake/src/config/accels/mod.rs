//! Accelerator tables (B1-7, design R3-7): an app's runtime keys, which no
//! file of the app states (`gtk_application_set_accels_for_action`), read
//! off its opened UI by a probe and kept as data in the configs repo, one
//! file per app id, each entry for one binary build-id. snake reads them
//! and never runs the probe.
//!
//! A table applies only to the binary it was read from: an entry is used
//! while the binary's ELF build-id (`NT_GNU_BUILD_ID`, read by the
//! harvest) is the entry's. A binary with another build-id or none gets
//! no table keys, only the static sources (plan X1).
//!
//! Lookup, like curated menus: the user's directory
//! (`~/.config/escapefromny/accels/`), then the shipped one
//! (`/usr/share/escapefromny/accels/`), each by `<app id>.json` compared
//! case-insensitively. The first file that loads and holds an entry for
//! the build-id wins, whole: entries are never merged across files. A
//! file that cannot be used is reported and skipped.

mod format;
pub(crate) mod strict;

use std::path::{Path, PathBuf};

use crate::config::curated::LoadError;

pub(crate) use format::FORMAT;

/// Where shipped tables are expected (nothing installs them yet).
pub(crate) const SHIPPED_ACCELS_DIR: &str = "/usr/share/escapefromny/accels";
/// Overrides the shipped tables directory (packaging, and the tests).
pub(crate) const SHIPPED_ENV: &str = "SNAKE_SHIPPED_ACCELS_DIR";

/// A loaded table file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Table {
    pub(crate) path: PathBuf,
    pub(crate) app_id: String,
    pub(crate) builds: Vec<Build>,
}

/// The keys of one binary build.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Build {
    /// Lowercase hex, as the harvest reads it.
    pub(crate) build_id: String,
    /// What wrote the entry, with its version.
    pub(crate) tool: String,
    /// When (`YYYY-MM-DD`).
    pub(crate) date: String,
    pub(crate) accels: Vec<Entry>,
}

/// One action (and target) and its key.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) action: String,
    /// The target as plain text.
    pub(crate) target: Option<String>,
    /// In the form `crate::layout::accel::canonical` writes.
    pub(crate) accel: String,
}

impl Table {
    /// The entry for `build_id`, if the table has one.
    pub(crate) fn build(&self, build_id: &str) -> Option<&Build> {
        self.builds
            .iter()
            .find(|b| b.build_id.eq_ignore_ascii_case(build_id))
    }
}

/// Parses a table file's text; `path` only names it in errors.
pub(crate) fn parse(text: &str, path: &Path) -> Result<Table, LoadError> {
    let error = |(at, message): (String, String)| LoadError {
        file: path.into(),
        at,
        message,
    };
    let value =
        strict::parse(text).map_err(|e| error((String::new(), format!("not valid JSON: {e}"))))?;
    let mut table = format::parse(&value).map_err(error)?;
    table.path = path.into();
    Ok(table)
}

/// Reads and parses the table file at `path`.
pub(crate) fn load(path: &Path) -> Result<Table, LoadError> {
    let text = std::fs::read_to_string(path).map_err(|e| LoadError {
        file: path.into(),
        at: String::new(),
        message: format!("cannot read the file: {e}"),
    })?;
    parse(&text, path)
}

/// The directories tables are read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AccelDirs {
    pub(crate) user: Option<PathBuf>,
    pub(crate) shipped: Option<PathBuf>,
}

impl AccelDirs {
    /// The user's under `$HOME`, then the shipped one ([`SHIPPED_ENV`]
    /// when set and not empty).
    pub(crate) fn standard() -> Self {
        let shipped = std::env::var_os(SHIPPED_ENV)
            .filter(|d| !d.is_empty())
            .map(PathBuf::from);
        AccelDirs {
            user: crate::paths::config_base_dir().map(|d| d.join("accels")),
            shipped: Some(shipped.unwrap_or_else(|| PathBuf::from(SHIPPED_ACCELS_DIR))),
        }
    }

    fn in_order(&self) -> impl Iterator<Item = &PathBuf> {
        self.user.iter().chain(self.shipped.iter())
    }
}

/// The outcome of a lookup.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Found {
    /// The table that holds the build, and its entry for it.
    pub(crate) table: Option<(PathBuf, Build)>,
    /// Files for the app that hold no entry for the build-id.
    pub(crate) stale: Vec<PathBuf>,
    /// Files for the app that could not be used.
    pub(crate) errors: Vec<LoadError>,
}

impl Found {
    /// One line for logs and `snake dump`.
    pub(crate) fn describe(&self, build_id: Option<&str>) -> String {
        match (&self.table, build_id) {
            (Some((path, b)), _) => format!(
                "{} (build-id {}, {} on {})",
                path.display(),
                b.build_id,
                b.tool,
                b.date
            ),
            (None, None) => "none (the binary has no build-id)".into(),
            (None, Some(id)) if self.stale.is_empty() => format!("none for build-id {id}"),
            (None, Some(id)) => {
                let files: Vec<String> =
                    self.stale.iter().map(|p| p.display().to_string()).collect();
                format!("none for build-id {id} (stale: {})", files.join(", "))
            }
        }
    }
}

/// The table entry for `app_id`'s binary with `build_id`.
pub(crate) fn find(app_id: &str, build_id: Option<&str>, dirs: &AccelDirs) -> Found {
    let mut found = Found::default();
    for dir in dirs.in_order() {
        let Some(path) = file_for(app_id, dir) else {
            continue;
        };
        match load(&path) {
            Ok(table) if !table.app_id.eq_ignore_ascii_case(app_id) => {
                found.errors.push(LoadError {
                    file: path,
                    at: "app_id".into(),
                    message: format!(
                        "names {:?}, not the app {app_id:?} its file name says",
                        table.app_id
                    ),
                })
            }
            Ok(table) => match build_id.and_then(|id| table.build(id)) {
                Some(build) => {
                    found.table = Some((path, build.clone()));
                    break;
                }
                None => found.stale.push(path),
            },
            Err(e) => found.errors.push(e),
        }
    }
    found
}

/// `<app id>.json` in `dir`, compared case-insensitively.
pub(crate) fn file_for(app_id: &str, dir: &Path) -> Option<PathBuf> {
    let wanted = format!("{app_id}.json");
    let mut hits: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(&wanted))
        })
        .collect();
    hits.sort();
    hits.into_iter().next()
}

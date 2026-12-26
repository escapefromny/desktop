//! Curated menus (M1): a complete menu set for one app, written by hand,
//! that wins whole over the automatic sources and fills the K1 frame.
//!
//! Two formats are read (see `configs/menus/FORMAT.md`):
//! - v2 (`{"format": 2, "menus": [...]}`): each menu tagged with its frame
//!   role, each item with an ordered list of sources (`v2.rs`);
//! - legacy (`{"defaults": {menu name: [entries]}}`), so files written for
//!   earlier snakes keep working (`legacy.rs`).
//!
//! Both load into the internal model (`crate::menu::Item`). Lookup, user
//! directory before the shipped one, is in `lookup.rs`.

pub(crate) mod gvariant;
mod legacy;
mod lookup;
mod v2;

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::menu::Item;

#[cfg(test)]
pub(crate) use lookup::display_names;
pub(crate) use lookup::{find_curated, find_display_name, read_display_names, MenuDirs};
#[cfg(test)]
pub(crate) use lookup::{Lookup, SHIPPED_MENUS_DIR};
#[cfg(test)]
pub(crate) use v2::MENUS_FORMAT;

/// Provenance of every item a curated file yields.
pub(crate) const PROVENANCE: &str = "curated";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    V2,
    Legacy,
}

/// A curated menu set, loaded.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Curated {
    /// The file it came from.
    pub(crate) path: PathBuf,
    pub(crate) format: Format,
    /// The top-level menus in the file's order: submenu items, tagged with
    /// their role in v2 (legacy menus are untagged; the frame detects them).
    pub(crate) menus: Vec<Item>,
}

/// Why a curated file could not be used.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LoadError {
    pub(crate) file: PathBuf,
    /// Where in the JSON, like `menus[1].items[3].sources[0]`; empty for
    /// the whole file.
    pub(crate) at: String,
    pub(crate) message: String,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.at.is_empty() {
            write!(f, "{}: {}", self.file.display(), self.message)
        } else {
            write!(f, "{}: at {}: {}", self.file.display(), self.at, self.message)
        }
    }
}

impl std::error::Error for LoadError {}

/// A problem found while walking the JSON: where, and what.
pub(crate) type Bad = (String, String);

/// Reads and parses the curated file at `path`. `Ok(None)`: a legacy file
/// whose `defaults` holds no menu, which earlier snakes treated as no
/// curated menu at all.
pub(crate) fn load(path: &Path) -> Result<Option<Curated>, LoadError> {
    let text = std::fs::read_to_string(path).map_err(|e| LoadError {
        file: path.into(),
        at: String::new(),
        message: format!("cannot read the file: {e}"),
    })?;
    parse(&text, path)
}

/// Parses the text of a curated file; `path` only names it in errors.
pub(crate) fn parse(text: &str, path: &Path) -> Result<Option<Curated>, LoadError> {
    let error = |(at, message): Bad| LoadError {
        file: path.into(),
        at,
        message,
    };
    let value: Value = serde_json::from_str(text).map_err(|e| error((String::new(), format!("not valid JSON: {e}"))))?;
    let Value::Object(root) = &value else {
        return Err(error((String::new(), "expected a JSON object at the top".into())));
    };
    // A legacy file may carry a `format` key of its own (a note, say), so
    // `defaults` decides: format 2 has `format` and never `defaults` (M1-6).
    let (format, menus) = if root.contains_key("format") && !root.contains_key("defaults") {
        (Format::V2, v2::parse(root).map_err(error)?)
    } else if root.contains_key("defaults") {
        (Format::Legacy, legacy::parse(text).map_err(error)?)
    } else {
        let message = "not a menu file: expected \"format\": 2 (see FORMAT.md) or a legacy \"defaults\" object";
        return Err(error((String::new(), message.into())));
    };
    if menus.is_empty() {
        return Ok(None);
    }
    Ok(Some(Curated {
        path: path.into(),
        format,
        menus,
    }))
}

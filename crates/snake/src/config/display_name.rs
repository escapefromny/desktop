//! `names.json` in a menus directory: app id → the name snake gives the
//! app (`menus/FORMAT.md` in the configs repo). Two shapes:
//!
//! - format 1, `{"format": 1, "names": {"google-chrome": "Chrome"}}`:
//!   strict, like the accelerator tables. An unknown field, a repeated key,
//!   a name that is not a string or is blank, or two ids that differ only
//!   in case is an error naming the file and the place, and the file
//!   names nothing. So is any `format` but 1.
//! - unversioned, `{"google-chrome": "Chrome"}`: read as before. A file
//!   that does not parse as an object of strings names nothing, silently.
//!
//! A file is read as format 1 when its top level has a `format` that is
//! not a string. In the unversioned shape every value is a name, a string,
//! so such a member can never be an entry there; a string `format` is the
//! entry for the app id `format`.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value};

use crate::config::accels::strict;
use crate::config::curated::{Bad, LoadError};

/// The file's name in a menus directory.
pub(crate) const NAMES_FILE: &str = "names.json";
/// The format version of `names.json` this snake reads.
pub(crate) const NAMES_FORMAT: u64 = 1;

/// App id, as written → name.
pub(crate) type Names = HashMap<String, String>;

/// The entries of `names.json` in `config_dir` (a menus directory).
/// `Ok(None)`: the directory has no usable file of the unversioned shape
/// (none, unreadable, not an object of strings), which names nothing as
/// before. `Err`: a format 1 file (or one with an unknown format) that
/// cannot be used.
pub(crate) fn load_names(config_dir: &Path) -> Result<Option<Names>, LoadError> {
    let path = config_dir.join(NAMES_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    parse_names(&text, &path)
}

/// Parses the text of a `names.json`; `path` only names it in errors.
pub(crate) fn parse_names(text: &str, path: &Path) -> Result<Option<Names>, LoadError> {
    let error = |(at, message): Bad| LoadError {
        file: path.into(),
        at,
        message,
    };
    let loose: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return Ok(None),
    };
    if !is_versioned(&loose) {
        return Ok(serde_json::from_value(loose).ok());
    }
    let value =
        strict::parse(text).map_err(|e| error((String::new(), format!("not valid JSON: {e}"))))?;
    versioned(&value).map(Some).map_err(error)
}

/// Whether a parsed `names.json` is in the versioned shape.
fn is_versioned(value: &Value) -> bool {
    value
        .as_object()
        .and_then(|root| root.get("format"))
        .is_some_and(|f| !f.is_string())
}

fn versioned(value: &Value) -> Result<Names, Bad> {
    let root = value.as_object().expect("checked by is_versioned");
    check_format(root, NAMES_FORMAT)?;
    if let Some(k) = root
        .keys()
        .find(|k| !k.starts_with('_') && *k != "format" && *k != "names")
    {
        return Err((
            k.clone(),
            "unknown field (allowed here: format, names)".into(),
        ));
    }
    let entries = match root.get("names") {
        None => return Err((String::new(), "missing \"names\"".into())),
        Some(Value::Object(o)) => o,
        Some(_) => return Err(("names".into(), "expected an object of app id → name".into())),
    };
    let mut names = Names::new();
    let mut seen: HashMap<String, &str> = HashMap::new();
    for (id, name) in entries {
        let at = format!("names.{id}");
        if id.trim().is_empty() {
            return Err((at, "empty app id".into()));
        }
        let Value::String(name) = name else {
            return Err((at, "expected the app's name as a string".into()));
        };
        if name.trim().is_empty() {
            return Err((at, "empty name".into()));
        }
        if let Some(other) = seen.insert(id.to_lowercase(), id) {
            return Err((
                at,
                format!("the same app id as names.{other} (ids match case-insensitively)"),
            ));
        }
        names.insert(id.clone(), name.clone());
    }
    Ok(names)
}

/// The top-level `format` of a versioned file must be `reads`. The error
/// names the value found and the version this snake reads, as for menus
/// and accelerator tables.
pub(crate) fn check_format(root: &Map<String, Value>, reads: u64) -> Result<(), Bad> {
    if root.get("format").and_then(Value::as_u64) == Some(reads) {
        return Ok(());
    }
    let found = root
        .get("format")
        .map(Value::to_string)
        .unwrap_or_else(|| "none".into());
    Err((
        "format".into(),
        format!("unsupported format {found}: this snake reads format {reads}"),
    ))
}

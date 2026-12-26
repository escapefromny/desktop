//! A border config file's two shapes (`borders/FORMAT.md` in the configs
//! repo):
//!
//! - format 1, keyed under `apps` so no app id can be taken for a field:
//!   `{"format": 1, "defaults": {...}, "apps": {"<app id>": {"<wm_class>": {...}}}}`.
//!   Strict about its structure: an unknown top-level field (other than
//!   `_` comments), a repeated key, `defaults`, `apps`, an app or a
//!   WM_CLASS entry that is not an object is an error naming the file and
//!   the place, and the file is not used. So is any `format` but 1. The
//!   settings themselves are passed on as written, as before.
//! - unversioned, `{"defaults": {...}, "<app id>": {"<wm_class>": {...}}}`:
//!   read as before. A file that does not parse, or whose top level is not
//!   an object, counts as no file, silently.
//!
//! A file is read as format 1 when its top level has a `format` that is
//! not an object. In the unversioned shape an app id's value is an object,
//! so such a member can never be an app there; an object `format` is the
//! entry for the app id `format`.

use serde_json::{Map, Value};

use crate::config::accels::strict;
use crate::config::curated::{Bad, LoadError};
use crate::config::display_name::check_format;

/// The format version of border configs this snake reads.
pub(crate) const BORDERS_FORMAT: u64 = 1;

/// A border config file, loaded.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BorderFile {
    /// Settings for every window the file matches.
    pub(crate) defaults: Map<String, Value>,
    /// App id → WM_CLASS → settings. In an unversioned file, the whole top
    /// level, as before.
    pub(crate) apps: Map<String, Value>,
}

impl BorderFile {
    /// The settings for a window: `defaults` with the window's own laid
    /// over them, or None when the file has no entry for it (`defaults`
    /// alone never applies) or the app id or WM_CLASS is empty.
    pub(crate) fn settings(&self, app_id: &str, wm_class: &str) -> Option<Map<String, Value>> {
        if app_id.is_empty() || wm_class.is_empty() {
            return None;
        }
        let own = self
            .apps
            .get(app_id)?
            .as_object()?
            .get(wm_class)?
            .as_object()?;
        let mut merged = self.defaults.clone();
        for (k, v) in own {
            merged.insert(k.clone(), v.clone());
        }
        Some(merged)
    }
}

/// Parses a border config's text; `path` only names it in errors.
/// `Ok(None)`: an unversioned file that does not parse as an object, which
/// counts as no file.
pub(crate) fn parse(text: &str, path: &std::path::Path) -> Result<Option<BorderFile>, LoadError> {
    let error = |(at, message): Bad| LoadError {
        file: path.into(),
        at,
        message,
    };
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else {
        return Ok(None);
    };
    if root.get("format").is_none_or(Value::is_object) {
        let defaults = root
            .get("defaults")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        return Ok(Some(BorderFile {
            defaults,
            apps: root,
        }));
    }
    let value =
        strict::parse(text).map_err(|e| error((String::new(), format!("not valid JSON: {e}"))))?;
    versioned(value.as_object().expect("an object, parsed above"))
        .map(Some)
        .map_err(error)
}

fn versioned(root: &Map<String, Value>) -> Result<BorderFile, Bad> {
    check_format(root, BORDERS_FORMAT)?;
    let allowed = ["format", "defaults", "apps"];
    if let Some(k) = root
        .keys()
        .find(|k| !k.starts_with('_') && !allowed.contains(&k.as_str()))
    {
        return Err((
            k.clone(),
            format!("unknown field (allowed here: {})", allowed.join(", ")),
        ));
    }
    let defaults = match root.get("defaults") {
        None => Map::new(),
        Some(v) => object(v, "defaults", "the settings for every window")?.clone(),
    };
    let apps = match root.get("apps") {
        None => return Err((String::new(), "missing \"apps\"".into())),
        Some(v) => object(v, "apps", "app id → WM_CLASS → settings")?,
    };
    for (app_id, classes) in apps {
        let at = format!("apps.{app_id}");
        if app_id.is_empty() {
            return Err((at, "empty app id".into()));
        }
        for (wm_class, settings) in object(classes, &at, "WM_CLASS → settings")? {
            let at = format!("{at}.{wm_class}");
            if wm_class.is_empty() {
                return Err((at, "empty WM_CLASS".into()));
            }
            object(settings, &at, "the window's settings")?;
        }
    }
    Ok(BorderFile {
        defaults,
        apps: apps.clone(),
    })
}

fn object<'a>(value: &'a Value, at: &str, what: &str) -> Result<&'a Map<String, Value>, Bad> {
    value
        .as_object()
        .ok_or_else(|| (at.to_string(), format!("expected an object: {what}")))
}

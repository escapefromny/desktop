//! Writing a probe's result into an accelerator table (format 1,
//! `accels/FORMAT.md` in the configs repo).
//!
//! The build for the probed build-id is added, or replaces the one with
//! that build-id in place; other builds and every `_` comment stay. An
//! existing file that does not load is never written over. The text is
//! laid out the same way every time (keys of a build sorted by action,
//! then target), so probing the same build again changes only the date.
//! The result is loaded with snake's own reader before it is written.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::pair::Key;
use crate::config::accels::{file_for, parse, FORMAT};

/// The comment a new file starts with.
const NOTE: &str =
    "Runtime keys read from the app's opened shortcuts dialog by snake probe-accels; see FORMAT.md";

/// The entry for one probed build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewBuild {
    pub(crate) build_id: String,
    pub(crate) tool: String,
    pub(crate) date: String,
    pub(crate) keys: Vec<Key>,
}

/// The table text with `build` merged into `existing` (the current file's
/// text, if any). `path` names the file in errors.
pub(crate) fn merge(
    existing: Option<&str>,
    path: &Path,
    app_id: &str,
    build: &NewBuild,
) -> Result<String, String> {
    let mut top = match existing {
        Some(text) => {
            let table = parse(text, path)
                .map_err(|e| format!("not writing over a file that does not load: {e}"))?;
            if !table.app_id.eq_ignore_ascii_case(app_id) {
                return Err(format!(
                    "{}: names {:?}, not {app_id:?}; not writing over it",
                    path.display(),
                    table.app_id
                ));
            }
            match serde_json::from_str::<Value>(text) {
                Ok(Value::Object(m)) => m,
                _ => return Err(format!("{}: not a JSON object", path.display())),
            }
        }
        None => {
            let mut m = Map::new();
            m.insert("app_id".into(), app_id.into());
            m.insert("_note".into(), NOTE.into());
            m.insert("builds".into(), Value::Array(Vec::new()));
            m
        }
    };
    top.insert("format".into(), FORMAT.into());
    let new = build_value(build);
    let Some(Value::Array(builds)) = top.get_mut("builds") else {
        return Err(format!("{}: no builds list", path.display()));
    };
    match builds
        .iter()
        .position(|b| b["build_id"] == build.build_id.as_str())
    {
        Some(i) => builds[i] = new,
        None => builds.push(new),
    }
    let text = render(&top);
    // Never write what snake would not load.
    let table = parse(&text, path).map_err(|e| format!("the new table does not load: {e}"))?;
    let ok = table
        .build(&build.build_id)
        .is_some_and(|b| b.accels.len() == build.keys.len());
    if !ok {
        return Err("the new table does not hold the probed build".into());
    }
    Ok(text)
}

/// Merges `build` into `<out>/<app id>.json` (an existing file of that
/// name in any case) and writes it through a temporary file. Returns the
/// path written.
pub(crate) fn write(out: &Path, app_id: &str, build: &NewBuild) -> Result<PathBuf, String> {
    let path = file_for(app_id, out).unwrap_or_else(|| out.join(format!("{app_id}.json")));
    let existing = match std::fs::read_to_string(&path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let text = merge(existing.as_deref(), &path, app_id, build)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("table");
    let tmp = out.join(format!(".{name}.probe-tmp"));
    let written = std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &path));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(path)
}

fn build_value(b: &NewBuild) -> Value {
    let accels: Vec<Value> = b
        .keys
        .iter()
        .map(|k| {
            let mut m = Map::new();
            m.insert("action".into(), k.action.clone().into());
            if let Some(t) = &k.target {
                m.insert("target".into(), t.clone().into());
            }
            m.insert("accel".into(), k.accel.clone().into());
            Value::Object(m)
        })
        .collect();
    let mut m = Map::new();
    m.insert("build_id".into(), b.build_id.clone().into());
    m.insert("tool".into(), b.tool.clone().into());
    m.insert("date".into(), b.date.clone().into());
    m.insert("accels".into(), Value::Array(accels));
    Value::Object(m)
}

/// `keys` in this order, then the comments (`_…`) sorted, then the rest
/// sorted (a build's `accels`, the only other field, comes last).
fn ordered<'a>(m: &'a Map<String, Value>, keys: &[&str]) -> Vec<(&'a String, &'a Value)> {
    let mut out: Vec<(&String, &Value)> = keys.iter().filter_map(|k| m.get_key_value(*k)).collect();
    let mut rest: Vec<(&String, &Value)> = m
        .iter()
        .filter(|(k, _)| !keys.contains(&k.as_str()))
        .collect();
    rest.sort_by_key(|(k, _)| (!k.starts_with('_'), k.to_string()));
    out.extend(rest);
    out
}

fn string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// An accel entry on one line; anything not a plain field as JSON.
fn entry_line(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let parts: Vec<String> = ordered(m, &["action", "target", "accel"])
                .into_iter()
                .map(|(k, v)| format!("{}: {}", string(k), v))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        other => other.to_string(),
    }
}

fn build_block(v: &Value, pad: &str) -> String {
    let Value::Object(m) = v else {
        return format!("{pad}{v}");
    };
    let inner = format!("{pad}  ");
    let mut lines = Vec::new();
    for (k, val) in ordered(m, &["build_id", "tool", "date"]) {
        let text = match (k.as_str(), val) {
            ("accels", Value::Array(a)) if a.is_empty() => "[]".to_string(),
            ("accels", Value::Array(a)) => {
                let rows: Vec<String> = a
                    .iter()
                    .map(|e| format!("{inner}  {}", entry_line(e)))
                    .collect();
                format!("[\n{}\n{inner}]", rows.join(",\n"))
            }
            _ => val.to_string(),
        };
        lines.push(format!("{inner}{}: {text}", string(k)));
    }
    format!("{pad}{{\n{}\n{pad}}}", lines.join(",\n"))
}

fn render(top: &Map<String, Value>) -> String {
    let mut lines = Vec::new();
    let mut builds = None;
    for (k, v) in ordered(top, &["format", "app_id"]) {
        if k == "builds" {
            builds = Some(v);
            continue;
        }
        lines.push(format!("  {}: {v}", string(k)));
    }
    if let Some(Value::Array(list)) = builds {
        let blocks: Vec<String> = list.iter().map(|b| build_block(b, "    ")).collect();
        lines.push(format!("  \"builds\": [\n{}\n  ]", blocks.join(",\n")));
    }
    format!("{{\n{}\n}}\n", lines.join(",\n"))
}

/// Today's date in local time, `YYYY-MM-DD`.
pub(crate) fn today() -> String {
    // SAFETY: time(NULL) and localtime_r with a zeroed out-parameter
    // (glibc reads the zone, TZ else /etc/localtime, on first use).
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return "1970-01-01".into();
        }
        format!(
            "{:04}-{:02}-{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday
        )
    }
}

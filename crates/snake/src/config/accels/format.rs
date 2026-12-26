//! Format 1 of the accelerator table (`accels/FORMAT.md` in the configs
//! repo): one file per app id, holding the app's runtime keys per binary
//! build-id.
//!
//! ```json
//! {"format": 1, "app_id": "org.example.Viewer", "builds": [
//!   {"build_id": "0a27…", "tool": "snake probe-accels 0.1.0", "date": "2026-12-08",
//!    "accels": [{"action": "win.close", "accel": "<Primary>w"}]}
//! ]}
//! ```
//!
//! Strict, like the menus' format 2: an unknown field, a key repeated in
//! one object, a repeated build-id, a repeated action and target in one
//! build, or an accelerator that is not one GTK accelerator is an error
//! naming the place. Fields starting with `_` are comments.

use serde_json::{Map, Value};

use super::{Build, Entry, Table};
use crate::config::curated::gvariant::is_gvariant_text;
use crate::config::curated::Bad;
use crate::config::display_name::check_format;
use crate::layout::accel::canonical;

/// The format version this snake reads.
pub(crate) const FORMAT: u64 = 1;

pub(super) fn parse(root: &Value) -> Result<Table, Bad> {
    let root = object(root, "")?;
    // The version first: a file of another version is refused as such,
    // whatever fields it has.
    check_format(root, FORMAT)?;
    fields(root, "", &["format", "app_id", "builds"])?;
    let app_id = required(root, "", "app_id")?;
    if app_id.contains(char::is_whitespace) || app_id.contains('/') {
        return Err((
            "app_id".into(),
            format!("{app_id:?} is not an app id like \"org.example.App\""),
        ));
    }
    let list = array(root, "", "builds")?;
    if list.is_empty() {
        return Err((
            "builds".into(),
            "empty: a table holds at least one build".into(),
        ));
    }
    let mut builds: Vec<Build> = vec![];
    for (i, b) in list.iter().enumerate() {
        let at = format!("builds[{i}]");
        let build = build(b, &at)?;
        if let Some(j) = builds.iter().position(|o| o.build_id == build.build_id) {
            return Err((
                format!("{at}.build_id"),
                format!("the same build-id as builds[{j}]"),
            ));
        }
        builds.push(build);
    }
    Ok(Table {
        path: Default::default(),
        app_id: app_id.into(),
        builds,
    })
}

fn build(value: &Value, at: &str) -> Result<Build, Bad> {
    let obj = object(value, at)?;
    fields(obj, at, &["build_id", "tool", "date", "accels"])?;
    let build_id = required(obj, at, "build_id")?;
    let hex = build_id
        .chars()
        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    if !hex || build_id.len() % 2 != 0 || !(2..=128).contains(&build_id.len()) {
        let message = format!(
            "{build_id:?} is not a build-id: lowercase hex, as `file` or `readelf -n` prints it"
        );
        return Err((join(at, "build_id"), message));
    }
    let tool = required(obj, at, "tool")?;
    let date = required(obj, at, "date")?;
    if !is_date(date) {
        return Err((
            join(at, "date"),
            format!("{date:?} is not a date like \"2026-12-08\""),
        ));
    }
    let mut accels: Vec<Entry> = vec![];
    for (i, e) in array(obj, at, "accels")?.iter().enumerate() {
        let at = format!("{}[{i}]", join(at, "accels"));
        let e = entry(e, &at)?;
        if let Some(j) = accels
            .iter()
            .position(|o| o.action == e.action && o.target == e.target)
        {
            return Err((at, format!("the same action and target as accels[{j}]")));
        }
        accels.push(e);
    }
    Ok(Build {
        build_id: build_id.into(),
        tool: tool.into(),
        date: date.into(),
        accels,
    })
}

fn entry(value: &Value, at: &str) -> Result<Entry, Bad> {
    let obj = object(value, at)?;
    fields(obj, at, &["action", "target", "accel"])?;
    let action = required(obj, at, "action")?;
    if !(crate::actions::action_name_is_valid(action) && action.contains('.')) {
        return Err((
            join(at, "action"),
            format!("{action:?} is not an action name like \"win.close\""),
        ));
    }
    let target = match obj.get("target") {
        None => None,
        Some(_) => Some(required(obj, at, "target")?),
    };
    if let Some(t) = target.filter(|t| is_gvariant_text(t)) {
        let message =
            format!("{t:?} is GVariant text: write the value plain, like \"fit-width\" or \"5\"");
        return Err((join(at, "target"), message));
    }
    let accel = required(obj, at, "accel")?;
    let parsed =
        canonical(accel).filter(|_| !accel.contains(|c: char| c.is_whitespace() || c == '|'));
    let Some(accel) = parsed else {
        let message =
            format!("{accel:?} is not one GTK accelerator like \"<Primary><Shift>t\" or \"F11\"");
        return Err((join(at, "accel"), message));
    };
    Ok(Entry {
        action: action.into(),
        target: target.map(Into::into),
        accel,
    })
}

/// `YYYY-MM-DD` with a month and a day in range.
fn is_date(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let num = |p: &str, len: usize| {
        (p.len() == len && p.chars().all(|c| c.is_ascii_digit()))
            .then(|| p.parse::<u32>().ok())
            .flatten()
    };
    match parts.as_slice() {
        [y, m, d] => {
            num(y, 4).is_some()
                && num(m, 2).is_some_and(|m| (1..=12).contains(&m))
                && num(d, 2).is_some_and(|d| (1..=31).contains(&d))
        }
        _ => false,
    }
}

fn object<'a>(value: &'a Value, at: &str) -> Result<&'a Map<String, Value>, Bad> {
    value
        .as_object()
        .ok_or_else(|| (at.to_string(), "expected an object".to_string()))
}

/// A string field that must be there and not blank.
fn required<'a>(obj: &'a Map<String, Value>, at: &str, key: &str) -> Result<&'a str, Bad> {
    match obj.get(key) {
        None => Err((at.into(), format!("missing \"{key}\""))),
        Some(Value::String(s)) if s.trim().is_empty() => Err((join(at, key), "empty".into())),
        Some(Value::String(s)) if s.trim() != s => {
            Err((join(at, key), "has spaces around it".into()))
        }
        Some(Value::String(s)) => Ok(s),
        Some(_) => Err((join(at, key), "expected a string".into())),
    }
}

fn array<'a>(obj: &'a Map<String, Value>, at: &str, key: &str) -> Result<&'a Vec<Value>, Bad> {
    match obj.get(key) {
        None => Err((at.into(), format!("missing \"{key}\""))),
        Some(Value::Array(a)) => Ok(a),
        Some(_) => Err((join(at, key), "expected a list".into())),
    }
}

/// Unknown fields are errors; `_`-prefixed ones are comments.
fn fields(obj: &Map<String, Value>, at: &str, allowed: &[&str]) -> Result<(), Bad> {
    match obj
        .keys()
        .find(|k| !k.starts_with('_') && !allowed.contains(&k.as_str()))
    {
        Some(k) => Err((
            join(at, k),
            format!("unknown field (allowed here: {})", allowed.join(", ")),
        )),
        None => Ok(()),
    }
}

fn join(at: &str, key: &str) -> String {
    if at.is_empty() {
        key.into()
    } else {
        format!("{at}.{key}")
    }
}

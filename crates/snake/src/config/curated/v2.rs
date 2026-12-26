//! The v2 curated format (FORMAT.md in the configs repo):
//!
//! ```json
//! {"format": 2, "menus": [
//!   {"role": "file", "label": "File", "items": [
//!     {"label": "Save", "accel": "<Primary>s", "sources": [{"action": "win.save"}]},
//!     "---",
//!     {"label": "Recent", "items": [...]}
//!   ]}
//! ]}
//! ```
//!
//! Strict: unknown fields are errors (a typo would otherwise drop a source
//! silently), except fields whose name starts with `_`, which are comments.
//! Every error names the place in the JSON.

use serde_json::{Map, Value};

use super::gvariant::is_gvariant_text;
use super::{Bad, PROVENANCE};
use crate::config::display_name::check_format;
use crate::frame::keys::normalize_accel;
use crate::menu::{Item, MenuRole, Source};

/// The format version of curated menus this snake reads (besides the
/// unversioned legacy shape).
pub(crate) const MENUS_FORMAT: u64 = 2;

pub(super) fn parse(root: &Map<String, Value>) -> Result<Vec<Item>, Bad> {
    // The version first: a file of another version is refused as such,
    // whatever fields it has.
    check_format(root, MENUS_FORMAT)?;
    check_fields(root, "", &["format", "menus"])?;
    let menus = list(root, "", "menus")?.ok_or_else(|| (String::new(), "missing \"menus\"".to_string()))?;
    if menus.is_empty() {
        return Err(("menus".into(), "no menus: a curated file holds the app's whole menu set".into()));
    }
    menus.iter().enumerate().map(|(i, m)| menu(m, &format!("menus[{i}]"))).collect()
}

fn menu(value: &Value, at: &str) -> Result<Item, Bad> {
    let obj = object(value, at)?;
    check_fields(obj, at, &["role", "label", "items"])?;
    let role = match string(obj, at, "role")? {
        None => return Err((at.into(), "missing \"role\" (app, file, edit, view, window, help or none)".into())),
        Some("app") => MenuRole::App,
        Some("file") => MenuRole::File,
        Some("edit") => MenuRole::Edit,
        Some("view") => MenuRole::View,
        Some("window") => MenuRole::Window,
        Some("help") => MenuRole::Help,
        Some("none") => MenuRole::Own,
        Some(other) => {
            let message = format!("unknown role {other:?} (expected app, file, edit, view, window, help or none)");
            return Err((join(at, "role"), message));
        }
    };
    // AppName's own label is the app's name; any other menu needs one that
    // is not blank, or the bar shows an empty title.
    let label = match role {
        MenuRole::App => string(obj, at, "label")?.unwrap_or_default(),
        _ => required_label(obj, at)?,
    };
    let children = children(obj, at)?.ok_or_else(|| (at.to_string(), "missing \"items\"".to_string()))?;
    Ok(Item::submenu(label, children).with_provenance(PROVENANCE).with_role(role))
}

/// The `items` of a menu or submenu, which must hold at least one entry.
fn children(obj: &Map<String, Value>, at: &str) -> Result<Option<Vec<Item>>, Bad> {
    let Some(items) = list(obj, at, "items")? else {
        return Ok(None);
    };
    let at = join(at, "items");
    if items.is_empty() {
        return Err((at, "empty: leave the menu out instead".into()));
    }
    let entries: Result<Vec<Item>, Bad> = items.iter().enumerate().map(|(i, e)| entry(e, &format!("{at}[{i}]"))).collect();
    Ok(Some(entries?))
}

fn entry(value: &Value, at: &str) -> Result<Item, Bad> {
    match value {
        Value::String(s) if s == "---" => Ok(Item::separator().with_provenance(PROVENANCE)),
        Value::String(s) => Err((at.into(), format!("unknown string {s:?}: only \"---\" (a separator) is allowed"))),
        Value::Object(obj) if obj.contains_key("items") => {
            check_fields(obj, at, &["label", "items"])?;
            let children = children(obj, at)?.unwrap_or_default();
            Ok(Item::submenu(required_label(obj, at)?, children).with_provenance(PROVENANCE))
        }
        Value::Object(obj) => leaf(obj, at),
        _ => Err((at.into(), "expected an item object or \"---\"".into())),
    }
}

fn leaf(obj: &Map<String, Value>, at: &str) -> Result<Item, Bad> {
    check_fields(obj, at, &["label", "accel", "sources"])?;
    let label = required_label(obj, at)?;
    let mut item = Item::item(label).with_provenance(PROVENANCE);
    if let Some(sources) = list(obj, at, "sources")? {
        let at = join(at, "sources");
        for (i, s) in sources.iter().enumerate() {
            item.sources.extend(source(s, &format!("{at}[{i}]"))?);
        }
    }
    if let Some(accel) = string(obj, at, "accel")? {
        check_accel(accel, &join(at, "accel"))?;
        item.accel = accel.into();
        // The shown accelerator is also the last way to run the item,
        // unless the sources place a keystroke themselves.
        if !item.sources.iter().any(|s| matches!(s, Source::Keys { .. })) {
            item.sources.push(Source::Keys { accel: accel.into() });
        }
    }
    if item.sources.is_empty() {
        return Err((at.into(), "no way to run the item: give \"accel\" or \"sources\"".into()));
    }
    Ok(item)
}

/// One entry of `sources`. An action becomes an exported GTK action, then
/// the same name as an AT-SPI window action (the plan's source order); with
/// a target only the exported action, since AT-SPI lists no parameterized
/// actions, and an `app.` action likewise, since AT-SPI never lists `app.`
/// actions on a window (as for harvested items): such a source would only
/// ever be absent, which greys the item out (L1-4) instead of letting it
/// fall back to its keystroke when the exported one is missing (M1b-4).
fn source(value: &Value, at: &str) -> Result<Vec<Source>, Bad> {
    let obj = object(value, at)?;
    check_fields(obj, at, &["action", "target", "keys", "url", "exec"])?;
    let kinds: Vec<&str> = ["action", "keys", "url", "exec"].into_iter().filter(|k| obj.contains_key(*k)).collect();
    if kinds.len() != 1 {
        return Err((at.into(), "a source names exactly one of \"action\", \"keys\", \"url\" or \"exec\"".into()));
    }
    let kind = kinds[0];
    let target = string(obj, at, "target")?;
    if target.is_some() && kind != "action" {
        return Err((join(at, "target"), "\"target\" goes only with \"action\"".into()));
    }
    if let Some(target) = target {
        check_target(target, &join(at, "target"))?;
    }
    let text = string(obj, at, kind)?.unwrap_or_default();
    let at_kind = join(at, kind);
    if text.trim().is_empty() {
        return Err((at_kind, "empty".into()));
    }
    Ok(match kind {
        "action" => {
            let scoped = text.split_once('.').is_some_and(|(scope, name)| !scope.is_empty() && !name.is_empty());
            if !scoped || text.contains(char::is_whitespace) {
                return Err((at_kind, format!("{text:?} is not an action name like \"win.save\"")));
            }
            let gtk = Source::GtkAction { name: text.into(), target: target.map(Into::into) };
            if target.is_some() || text.starts_with("app.") {
                vec![gtk]
            } else {
                vec![gtk, Source::AtspiAction { name: text.into() }]
            }
        }
        "keys" => {
            check_accel(text, &at_kind)?;
            vec![Source::Keys { accel: text.into() }]
        }
        "url" => vec![Source::Url(text.into())],
        _ => vec![Source::Exec(text.into())],
    })
}

/// A keystroke in GTK accelerator syntax: `<Primary><Shift>t`, `F11`.
fn check_accel(accel: &str, at: &str) -> Result<(), Bad> {
    let gtk_style = accel.starts_with('<') || !accel.contains('+');
    if accel != accel.trim() || !gtk_style || normalize_accel(accel).is_none() {
        return Err((at.into(), format!("{accel:?} is not a GTK accelerator like \"<Primary><Shift>t\" or \"F11\"")));
    }
    Ok(())
}

/// A target is the parameter's value as plain text (`pdf`, `5`, `true`),
/// read by the action's basic parameter type when the item runs. GVariant
/// text (`'pdf'`, `int32 5`, `@s 'x'`) would reach the app quoted or not
/// parse, so it is refused here, where the error can name the place. Plain
/// text that only starts like it (`@here`, `double click`) is kept.
fn check_target(target: &str, at: &str) -> Result<(), Bad> {
    if is_gvariant_text(target) {
        let message = format!("{target:?} is GVariant text: write the value plain, like \"pdf\", \"5\" or \"true\"");
        return Err((at.into(), message));
    }
    Ok(())
}

fn required_label<'a>(obj: &'a Map<String, Value>, at: &str) -> Result<&'a str, Bad> {
    match string(obj, at, "label")? {
        Some(label) if !label.trim().is_empty() => Ok(label),
        Some(_) => Err((join(at, "label"), "empty".into())),
        None => Err((at.into(), "missing \"label\"".into())),
    }
}

fn object<'a>(value: &'a Value, at: &str) -> Result<&'a Map<String, Value>, Bad> {
    value.as_object().ok_or_else(|| (at.to_string(), "expected an object".to_string()))
}

fn string<'a>(obj: &'a Map<String, Value>, at: &str, key: &str) -> Result<Option<&'a str>, Bad> {
    match obj.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err((join(at, key), "expected a string".into())),
    }
}

fn list<'a>(obj: &'a Map<String, Value>, at: &str, key: &str) -> Result<Option<&'a Vec<Value>>, Bad> {
    match obj.get(key) {
        None => Ok(None),
        Some(Value::Array(a)) => Ok(Some(a)),
        Some(_) => Err((join(at, key), "expected a list".into())),
    }
}

/// Unknown fields are errors; `_`-prefixed ones are comments.
fn check_fields(obj: &Map<String, Value>, at: &str, allowed: &[&str]) -> Result<(), Bad> {
    match obj.keys().find(|k| !k.starts_with('_') && !allowed.contains(&k.as_str())) {
        Some(k) => Err((join(at, k), format!("unknown field (allowed here: {})", allowed.join(", ")))),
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

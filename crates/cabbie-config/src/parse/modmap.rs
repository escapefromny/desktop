//! Modmap files: `[[modmap]]` and `[[multipurpose]]` tables.
//!
//! ```toml
//! [[modmap]]
//! name = "Forced numpad"
//! [modmap.map]
//! KP1 = "1"
//!
//! [[multipurpose]]
//! name = "Caps taps Escape, holds a plain Ctrl"
//! [multipurpose.map]
//! CAPSLOCK = { tap = "ESC", hold = { raw = "LEFTCTRL" } }
//! ```

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use toml::de::DeValue;

use super::keymap::{header, origin, tables};
use super::scope::Scope;
use super::value::{Val, check_keys, check_top_keys, in_file_order, inner_offset, string, table};
use crate::chord::{Role, Side, parse_key};
use crate::error::{Diag, Location};
use crate::keymap::{ModTarget, Modmap, ModmapKind, Multipurpose};
use crate::keys::Key;

/// Parses a `modmaps/*.toml` file. `[[modmap]]` and `[[multipurpose]]`
/// tables keep their relative order in the file.
pub(crate) fn modmaps(d: &mut Diag<'_>, path: &Arc<Path>, scope: &mut Scope<'_>) -> Vec<Modmap> {
    let text = d.text;
    let Some(doc) = super::config_document(d, text) else {
        return Vec::new();
    };
    let doc = doc.get_ref();
    check_top_keys(
        d,
        doc,
        &["modmap", "multipurpose"],
        "a modmap file (it holds [[modmap]] and [[multipurpose]] tables)",
    );
    let mut out = Vec::new();
    for (kind, v, t) in tables(d, doc, &["modmap", "multipurpose"]) {
        check_keys(d, t, &["name", "when", "map"], &format!("a {kind}"));
        let header = header(d, v, t, kind, scope);
        let multi = kind == "multipurpose";
        let mut plain = BTreeMap::new();
        let mut taps = BTreeMap::new();
        let mut ok = true;
        if let Some(m) = t.get("map").and_then(|m| table(d, m)) {
            let mut seen: BTreeMap<Key, (usize, &str)> = BTreeMap::new();
            for (k, value) in in_file_order(m) {
                let written = k.get_ref().as_ref();
                let key = parse_key(written)
                    .map_err(|e| d.error(inner_offset(d.text, k.span(), written, 0), e.to_string()))
                    .ok();
                let target = if multi {
                    multipurpose(d, value).map(|mp| (None, Some(mp)))
                } else {
                    target(d, value).map(|t| (Some(t), None))
                };
                let (Some(key), Some(target)) = (key, target) else {
                    ok = false;
                    continue;
                };
                if let Some(&(first_at, first)) = seen.get(&key) {
                    let line = Location::of(d.text, first_at).line;
                    d.error(
                        k.span().start,
                        format!("`{written}` is the same key as `{first}` on line {line}"),
                    );
                    ok = false;
                    continue;
                }
                seen.insert(key, (k.span().start, written));
                match target {
                    (Some(t), _) => {
                        plain.insert(key, t);
                    }
                    (_, Some(mp)) => {
                        taps.insert(key, mp);
                    }
                    _ => unreachable!("one of the two is set"),
                }
            }
        }
        let kind = if multi {
            ModmapKind::Multipurpose(taps)
        } else {
            ModmapKind::Plain(plain)
        };
        if let (Some((name, when)), true) = (header, ok) {
            out.push(Modmap {
                name,
                origin: origin(d, path, v),
                when,
                kind,
            });
        }
    }
    out
}

/// A modmap target: a role name (ignoring case), else a key name, or
/// `{ raw = KEY }`. Roles win, so `"Fn"` (in any case) is the Fn role,
/// never the `FN` key. Left-only roles are input roles only (inventory gap
/// G1).
fn target(d: &mut Diag<'_>, v: &Val<'_>) -> Option<ModTarget> {
    if let DeValue::Table(_) = v.get_ref() {
        return raw(d, v);
    }
    let s = string(d, v)?;
    if let Some(role) = Role::from_name_ignore_case(s) {
        if role.side() == Side::Left {
            d.error(
                v.span().start,
                format!("`{role}` only works on the left side of a keymap entry; a modmap target uses `{}`", role.base()),
            );
            return None;
        }
        return Some(ModTarget::Role(role));
    }
    match Key::from_name(s) {
        Some(key) => Some(ModTarget::Key(key)),
        None => {
            d.error(v.span().start, format!("unknown key or role `{s}`"));
            None
        }
    }
}

/// `{ raw = KEY }`: a modifier key held outside the role system, which
/// emits itself (inventory gap G3).
fn raw(d: &mut Diag<'_>, v: &Val<'_>) -> Option<ModTarget> {
    let t = table(d, v)?;
    check_keys(d, t, &["raw"], "a raw target");
    let Some(kv) = t.get("raw") else {
        d.error(v.span().start, "a target table needs `raw`");
        return None;
    };
    let s = string(d, kv)?;
    let Some(key) = Key::from_name(s) else {
        d.error(
            kv.span().start,
            parse_key(s).expect_err("not a key").to_string(),
        );
        return None;
    };
    if !ModTarget::RAW_KEYS.contains(&key) {
        d.error(
            kv.span().start,
            format!("`raw` keeps a modifier key out of the role system, and `{s}` is not a modifier key; map it to `\"{s}\"` instead"),
        );
        return None;
    }
    Some(ModTarget::Raw(key))
}

/// `{ tap = KEY, hold = KEY_OR_ROLE }`.
fn multipurpose(d: &mut Diag<'_>, v: &Val<'_>) -> Option<Multipurpose> {
    let t = table(d, v)?;
    check_keys(d, t, &["tap", "hold"], "a multipurpose entry");
    let tap = match t.get("tap") {
        None => {
            d.error(v.span().start, "a multipurpose entry needs `tap`");
            None
        }
        Some(tv) => string(d, tv).and_then(|s| match Key::from_name(s) {
            Some(key) => Some(key),
            None if Role::from_name_ignore_case(s).is_some() => {
                d.error(
                    tv.span().start,
                    format!("`{s}` is a role; `tap` must be a key"),
                );
                None
            }
            None => {
                d.error(
                    tv.span().start,
                    parse_key(s).expect_err("not a key").to_string(),
                );
                None
            }
        }),
    };
    let hold = match t.get("hold") {
        None => {
            d.error(v.span().start, "a multipurpose entry needs `hold`");
            None
        }
        Some(hv) => target(d, hv),
    };
    Some(Multipurpose {
        tap: tap?,
        hold: hold?,
    })
}

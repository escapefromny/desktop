//! Typed access to a spanned TOML tree, reporting mismatches to a [`Diag`].

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::error::Diag;

pub(crate) type Val<'i> = Spanned<DeValue<'i>>;
pub(crate) type Table<'i> = DeTable<'i>;

/// "a string", "an integer", … for messages.
pub(crate) fn describe(v: &DeValue<'_>) -> &'static str {
    match v {
        DeValue::String(_) => "a string",
        DeValue::Integer(_) => "an integer",
        DeValue::Float(_) => "a float",
        DeValue::Boolean(_) => "a boolean",
        DeValue::Datetime(_) => "a date-time",
        DeValue::Array(_) => "an array",
        DeValue::Table(_) => "a table",
    }
}

/// Reports that `v` should have been `expected`.
pub(crate) fn mismatch(d: &mut Diag<'_>, v: &Val<'_>, expected: &str) {
    d.error(
        v.span().start,
        format!("expected {expected}, found {}", describe(v.get_ref())),
    );
}

pub(crate) fn string<'a>(d: &mut Diag<'_>, v: &'a Val<'_>) -> Option<&'a str> {
    match v.get_ref() {
        DeValue::String(s) => Some(s),
        _ => {
            mismatch(d, v, "a string");
            None
        }
    }
}

pub(crate) fn boolean(d: &mut Diag<'_>, v: &Val<'_>) -> Option<bool> {
    match v.get_ref() {
        DeValue::Boolean(b) => Some(*b),
        _ => {
            mismatch(d, v, "true or false");
            None
        }
    }
}

pub(crate) fn table<'a, 'i>(d: &mut Diag<'_>, v: &'a Val<'i>) -> Option<&'a Table<'i>> {
    match v.get_ref() {
        DeValue::Table(t) => Some(t),
        _ => {
            mismatch(d, v, "a table");
            None
        }
    }
}

pub(crate) fn array<'a, 'i>(d: &mut Diag<'_>, v: &'a Val<'i>) -> Option<&'a [Val<'i>]> {
    match v.get_ref() {
        DeValue::Array(a) => Some(a),
        _ => {
            mismatch(d, v, "an array");
            None
        }
    }
}

/// An integer in `lo..=hi`, described as `what` in messages.
pub(crate) fn int_in(d: &mut Diag<'_>, v: &Val<'_>, lo: i64, hi: i64, what: &str) -> Option<i64> {
    let DeValue::Integer(i) = v.get_ref() else {
        mismatch(d, v, &format!("{what} as an integer"));
        return None;
    };
    match i64::from_str_radix(i.as_str(), i.radix()) {
        Ok(n) if (lo..=hi).contains(&n) => Some(n),
        _ => {
            d.error(v.span().start, format!("{what} must be from {lo} to {hi}"));
            None
        }
    }
}

/// A single value, or each element of an array: the "one or more" form.
pub(crate) fn one_or_many<'a, 'i>(v: &'a Val<'i>) -> &'a [Val<'i>] {
    match v.get_ref() {
        DeValue::Array(a) => a,
        _ => std::slice::from_ref(v),
    }
}

/// The entries of `t` in the order they are written. A parsed table
/// iterates by key, which matters wherever "the first one" is reported.
pub(crate) fn in_file_order<'a, 'i>(
    t: &'a Table<'i>,
) -> Vec<(&'a Spanned<toml::de::DeString<'i>>, &'a Val<'i>)> {
    let mut entries: Vec<_> = t.iter().collect();
    entries.sort_by_key(|(k, _)| k.span().start);
    entries
}

/// Reports every key of `t` not in `allowed`, at the key.
pub(crate) fn check_keys(d: &mut Diag<'_>, t: &Table<'_>, allowed: &[&str], what: &str) {
    unknown_keys(d, t, allowed, None, what);
}

/// [`check_keys`] for a file's top level, which may also hold the file's
/// `format` (checked by `config_document`); `format` is not listed in the
/// message.
pub(crate) fn check_top_keys(d: &mut Diag<'_>, t: &Table<'_>, allowed: &[&str], what: &str) {
    unknown_keys(d, t, allowed, Some(crate::FORMAT_KEY), what);
}

fn unknown_keys(d: &mut Diag<'_>, t: &Table<'_>, allowed: &[&str], also: Option<&str>, what: &str) {
    for (key, _) in t.iter() {
        let name: &str = key.get_ref().as_ref();
        if !allowed.contains(&name) && also != Some(name) {
            let reason = if allowed.is_empty() {
                format!("unknown key `{}` in {what}", key.get_ref())
            } else {
                format!(
                    "unknown key `{}` in {what}; expected {}",
                    key.get_ref(),
                    allowed.join(", ")
                )
            };
            d.error(key.span().start, reason);
        }
    }
}

/// The byte offset of byte `inner` of a string's contents, given the span
/// of the string as written. Falls back to the start of the span when the
/// literal is not a simple quoted or bare string (escapes, multi-line).
pub(crate) fn inner_offset(
    text: &str,
    span: std::ops::Range<usize>,
    contents: &str,
    inner: usize,
) -> usize {
    let written = text.get(span.clone()).unwrap_or("");
    if written == contents {
        return span.start + inner;
    }
    let quoted = written.len() == contents.len() + 2
        && (written.starts_with('"') || written.starts_with('\''))
        && written.get(1..written.len() - 1) == Some(contents);
    if quoted {
        span.start + 1 + inner
    } else {
        span.start
    }
}

/// Parses a chord written as the string `contents` at `span`, reporting an
/// error at the offending name inside the string.
pub(crate) fn chord_at<T>(
    d: &mut Diag<'_>,
    span: std::ops::Range<usize>,
    contents: &str,
) -> Option<T>
where
    T: std::str::FromStr<Err = crate::chord::ChordError>,
{
    match contents.parse() {
        Ok(chord) => Some(chord),
        Err(e) => {
            let at = inner_offset(d.text, span, contents, e.offset);
            d.error(at, e.to_string());
            None
        }
    }
}

/// An `exec` argument vector: a non-empty array of strings whose first
/// element (the program) is non-empty. No element may contain NUL. Nothing
/// is interpreted by a shell.
pub(crate) fn argv(d: &mut Diag<'_>, v: &Val<'_>) -> Option<Vec<String>> {
    let items = array(d, v)?;
    if items.is_empty() {
        d.error(v.span().start, "`exec` needs at least the program to run");
        return None;
    }
    let mut out = Vec::new();
    let mut ok = true;
    for (i, item) in items.iter().enumerate() {
        let Some(arg) = string(d, item) else {
            ok = false;
            continue;
        };
        if i == 0 && arg.is_empty() {
            d.error(item.span().start, "the program to `exec` is empty");
            ok = false;
        } else if arg.contains('\0') {
            d.error(item.span().start, "`exec` arguments cannot contain NUL");
            ok = false;
        }
        out.push(arg.to_owned());
    }
    ok.then_some(out)
}

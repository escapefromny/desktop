//! Parsing and validation of config files into the model types.
//!
//! Each file is parsed into a spanned TOML tree, then walked by hand so that
//! every semantic error points at the offending key or value and as many
//! errors as possible are reported in one pass.

pub(crate) mod action;
pub(crate) mod action_state;
pub(crate) mod groups;
pub(crate) mod keymap;
pub(crate) mod modmap;
pub(crate) mod pattern;
pub(crate) mod scope;
pub(crate) mod settings;
pub(crate) mod settings_more;
pub(crate) mod value;
pub(crate) mod when;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::error::Diag;
use value::{Val, describe};

/// Parses `text` as a TOML document, reporting every syntax error found.
/// Returns `None` if there were any, so no semantic check runs on a
/// partially parsed file.
pub(crate) fn document<'i>(d: &mut Diag<'_>, text: &'i str) -> Option<Spanned<DeTable<'i>>> {
    let (doc, errors) = DeTable::parse_recoverable(text);
    for e in &errors {
        let at = e.span().map_or(0, |s| s.start);
        d.error(at, format!("invalid TOML: {}", e.message()));
    }
    errors.is_empty().then_some(doc)
}

/// Parses `text` as a config file: a TOML document (see [`document`]) whose
/// top-level `format`, when it has one, is a version cabbie reads
/// ([`crate::FORMATS`]). A file without `format` reads as format 1. A file
/// whose `format` is unknown or not an integer is reported at the value
/// and read no further, like a file with a syntax error, so it is never
/// half read.
pub(crate) fn config_document<'i>(d: &mut Diag<'_>, text: &'i str) -> Option<Spanned<DeTable<'i>>> {
    let doc = document(d, text)?;
    match doc.get_ref().get(crate::FORMAT_KEY) {
        Some(v) if !known_format(d, v) => None,
        _ => Some(doc),
    }
}

/// Whether `v`, a file's `format`, is one cabbie reads; reports it if not.
fn known_format(d: &mut Diag<'_>, v: &Val<'_>) -> bool {
    let reads = crate::FORMATS
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let DeValue::Integer(i) = v.get_ref() else {
        let found = describe(v.get_ref());
        d.error(
            v.span().start,
            format!("`format` must be an integer, found {found}; this cabbie reads format {reads}"),
        );
        return false;
    };
    match i64::from_str_radix(i.as_str(), i.radix()) {
        Ok(n) if crate::FORMATS.contains(&n) => true,
        _ => {
            let written = d.text.get(v.span()).unwrap_or(i.as_str());
            d.error(
                v.span().start,
                format!("unsupported format {written}; this cabbie reads format {reads}"),
            );
            false
        }
    }
}

//! Looking a message up in a GNU gettext `.mo` catalog, and in the
//! catalogs gettext would search for a domain.

use std::path::{Path, PathBuf};

const MAGIC: u32 = 0x9504_12de;

/// The catalog directories gettext searches for a domain that was never
/// bound: Ubuntu's language packs first, then the default.
pub(crate) const LOCALE_DIRS: [&str; 2] = ["/usr/share/locale-langpack", "/usr/share/locale"];

/// The translation of `msgid` in catalog `data` (its first form when it
/// has plurals), None when the catalog is not a `.mo` file, lacks the
/// message, translates it as empty or not as UTF-8.
pub(crate) fn lookup(data: &[u8], msgid: &str) -> Option<String> {
    let word = |at: usize| -> Option<[u8; 4]> { data.get(at..at + 4)?.try_into().ok() };
    let read: fn([u8; 4]) -> u32 = match u32::from_le_bytes(word(0)?) {
        MAGIC => u32::from_le_bytes,
        m if m.swap_bytes() == MAGIC => u32::from_be_bytes,
        _ => return None,
    };
    let at = |i: usize| -> Option<usize> { Some(read(word(i)?) as usize) };
    if at(4)? >> 16 > 1 {
        return None; // an unknown major revision
    }
    let (count, originals, translations) = (at(8)?, at(12)?, at(16)?);
    let table_fits = |table: usize| {
        table
            .checked_add(count.checked_mul(8)?)
            .filter(|&end| end <= data.len())
    };
    table_fits(originals)?;
    table_fits(translations)?;
    let string = |table: usize, i: usize| -> Option<&[u8]> {
        let entry = table.checked_add(i.checked_mul(8)?)?;
        let (len, off) = (at(entry)?, at(entry + 4)?);
        data.get(off..off.checked_add(len)?)
    };
    // A plural entry's original is `msgid\0plural`: it matches on msgid.
    let original = |i| string(originals, i).and_then(|s| s.split(|&b| b == 0).next());
    let index = (0..count).find(|&i| original(i) == Some(msgid.as_bytes()))?;
    let translated = string(translations, index)?;
    let first = translated.split(|&b| b == 0).next().unwrap_or_default();
    let text = std::str::from_utf8(first).ok()?;
    (!text.is_empty()).then(|| text.to_string())
}

/// The catalog files gettext would read for `domain`, in order: each of
/// `languages` (already expanded to variants) under each of `dirs`.
pub(crate) fn catalogs(domain: &str, languages: &[String], dirs: &[PathBuf]) -> Vec<PathBuf> {
    if domain.is_empty() || domain.contains('/') {
        return Vec::new();
    }
    let file = format!("{domain}.mo");
    let mut out = Vec::new();
    for l in languages {
        out.extend(
            dirs.iter()
                .map(|d| d.join(l).join("LC_MESSAGES").join(&file)),
        );
    }
    out
}

/// dgettext: the first translation of `msgid` among the `catalogs` that
/// exist.
pub(crate) fn translate(msgid: &str, catalogs: &[PathBuf]) -> Option<String> {
    catalogs
        .iter()
        .filter_map(|p| read(p))
        .find_map(|data| lookup(&data, msgid))
}

fn read(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

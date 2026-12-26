//! GTK 3.24's own name for a menu button the app did not name (G1-12,
//! gtk4-inject-r2 RB2-1). GtkMenuButton's accessible answers such a
//! button `_("Menu")` in the `gtk30` gettext domain, so a menu titled by
//! that name has no title of the app's and is untitled (`resolve::gtk3`).
//!
//! ```text
//! let names = default_names(win.pid);   // ["Menu", "Menü"] for de_DE
//! names.iter().any(|n| n == title)      // a title GTK made up
//! ```
//!
//! English "Menu" always counts: GTK shows it when no catalog translates
//! it. The translation is the app's: each language its gettext may use,
//! from `/proc/<pid>/environ` (`LANGUAGE`'s list, then the first of
//! `LC_ALL`, `LC_MESSAGES`, `LANG`), looked up in `gtk30.mo` under
//! `/usr/share/locale-langpack` (Ubuntu's language packs) and
//! `/usr/share/locale`, as gettext tries a locale's names. Every such
//! language counts, not only the one gettext would pick: naming a button
//! exactly GTK's word in one of the app's own languages says nothing
//! either. Limits: an app whose environment cannot be read (another
//! user's, a Flatpak sandbox's) or whose catalog is not on the host (a
//! Flatpak runtime's) gets English only. A catalog is read once per
//! process (`CACHE`); one installed later counts after a restart.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// GTK's untranslated text, and the msgid looked up.
pub const ENGLISH: &str = "Menu";

const LOCALE_DIRS: [&str; 2] = ["/usr/share/locale-langpack", "/usr/share/locale"];
/// Bounds on what is read: an environment, a catalog (gtk30.mo is about
/// 300 KiB). A larger file is not read at all.
const MAX_ENVIRON: u64 = 1 << 20;
const MAX_CATALOG: u64 = 8 << 20;

/// Translation of `ENGLISH` by catalog path (None: no catalog or no
/// translation).
static CACHE: Mutex<BTreeMap<PathBuf, Option<String>>> = Mutex::new(BTreeMap::new());

/// The names GTK gives an unnamed menu button in the app `pid`: English
/// first, then its translations, deduplicated.
pub fn default_names(pid: u32) -> Vec<String> {
    let env = read_bounded(Path::new(&format!("/proc/{pid}/environ")), MAX_ENVIRON).unwrap_or_default();
    let dirs: Vec<&Path> = LOCALE_DIRS.iter().map(Path::new).collect();
    names_for(&languages(&env), &dirs)
}

/// `ENGLISH` and the first translation found for each of `languages`.
pub(crate) fn names_for(languages: &[String], dirs: &[&Path]) -> Vec<String> {
    let mut out = vec![ENGLISH.to_string()];
    for lang in languages {
        let found = candidates(lang)
            .iter()
            .flat_map(|name| dirs.iter().map(move |d| d.join(name).join("LC_MESSAGES/gtk30.mo")))
            .find_map(|path| cached(&path));
        if let Some(name) = found.filter(|n| !out.contains(n)) {
            out.push(name);
        }
    }
    out
}

fn cached(path: &Path) -> Option<String> {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry(path.to_path_buf())
        .or_insert_with(|| read_bounded(path, MAX_CATALOG).and_then(|mo| lookup(&mo, ENGLISH.as_bytes())))
        .clone()
}

/// The languages an environment (`KEY=value\0…`, as in
/// `/proc/<pid>/environ`) lets gettext use: `LANGUAGE`'s entries, then
/// the locale. "C" and "POSIX" translate nothing and are left out.
pub(crate) fn languages(environ: &[u8]) -> Vec<String> {
    let var = |key: &str| {
        environ
            .split(|b| *b == 0)
            .filter_map(|e| e.strip_prefix(key.as_bytes())?.strip_prefix(b"="))
            .next_back()
            .and_then(|v| std::str::from_utf8(v).ok())
            .filter(|v| !v.is_empty())
    };
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(var);
    let mut out: Vec<String> = Vec::new();
    for lang in var("LANGUAGE").into_iter().flat_map(|l| l.split(':')).chain(locale) {
        let base = lang.split(['.', '@']).next().unwrap_or("");
        if valid(lang) && !matches!(base, "C" | "POSIX") && !out.iter().any(|o| o == lang) {
            out.push(lang.to_string());
        }
    }
    out
}

/// A locale name safe to put in a path: `ll[_CC][.codeset][@modifier]`.
fn valid(lang: &str) -> bool {
    !lang.is_empty()
        && lang.len() <= 64
        && lang.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && lang.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '@' | '-'))
}

/// The catalog names gettext tries for `lang`, most specific first:
/// `ll_CC.cs@mod`, `ll_CC@mod`, `ll@mod`, `ll_CC.cs`, `ll_CC`, `ll`.
pub(crate) fn candidates(lang: &str) -> Vec<String> {
    let (rest, modifier) = lang.split_once('@').map_or((lang, None), |(r, m)| (r, Some(m)));
    let (rest, codeset) = rest.split_once('.').map_or((rest, None), |(r, c)| (r, Some(c)));
    let language = rest.split_once('_').map_or(rest, |(l, _)| l);
    let mut bases = vec![rest.to_string()];
    if let Some(cs) = codeset {
        bases.insert(0, format!("{rest}.{cs}"));
    }
    if language != rest {
        bases.push(language.to_string());
    }
    let mut out: Vec<String> = Vec::new();
    if let Some(m) = modifier {
        out.extend(bases.iter().map(|b| format!("{b}@{m}")));
    }
    out.extend(bases);
    out.dedup();
    out
}

fn read_bounded(path: &Path, max: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path).ok()?.take(max + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= max).then_some(data)
}

/// The translation of `msgid` (no context, no plural) in a GNU `.mo`
/// catalog, either byte order; None for a malformed catalog, a missing
/// or empty translation, or one that is not UTF-8.
pub(crate) fn lookup(mo: &[u8], msgid: &[u8]) -> Option<String> {
    let word = |at: usize, big: bool| -> Option<usize> {
        let b: [u8; 4] = mo.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) } as usize)
    };
    let big = match word(0, false)? {
        0x9504_12de => false,
        0xde12_0495 => true,
        _ => return None,
    };
    if word(4, big)? >> 16 > 1 {
        return None;
    }
    let (count, originals, translations) = (word(8, big)?, word(12, big)?, word(16, big)?);
    let table_end = |table: usize| count.checked_mul(8).and_then(|n| n.checked_add(table));
    if table_end(originals)? > mo.len() || table_end(translations)? > mo.len() {
        return None;
    }
    let string = |table: usize, i: usize| -> Option<&[u8]> {
        let at = table.checked_add(i.checked_mul(8)?)?;
        let (len, off) = (word(at, big)?, word(at + 4, big)?);
        mo.get(off..off.checked_add(len)?)
    };
    let i = (0..count).find(|&i| string(originals, i).is_some_and(|s| s == msgid))?;
    let text = string(translations, i)?;
    let first = text.split(|b| *b == 0).next().unwrap_or(text);
    std::str::from_utf8(first).ok().filter(|s| !s.trim().is_empty()).map(str::to_string)
}

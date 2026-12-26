//! The language lists an app's name is localized with: GLib's
//! `g_get_language_names` (for `Name[lang]` keys) and glibc gettext's (for
//! Ubuntu's gettext-translated desktop files).

use std::collections::HashMap;
use std::path::Path;

/// The locale environment variables, unset and empty alike as None.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LocaleVars {
    pub(crate) language: Option<String>,
    pub(crate) lc_all: Option<String>,
    pub(crate) lc_messages: Option<String>,
    pub(crate) lang: Option<String>,
}

impl LocaleVars {
    pub(crate) fn from_env() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        LocaleVars {
            language: var("LANGUAGE"),
            lc_all: var("LC_ALL"),
            lc_messages: var("LC_MESSAGES"),
            lang: var("LANG"),
        }
    }

    /// The LC_MESSAGES locale: LC_ALL, LC_MESSAGES, LANG, else C.
    fn messages_locale(&self) -> &str {
        [&self.lc_all, &self.lc_messages, &self.lang]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .find(|v| !v.is_empty())
            .unwrap_or("C")
    }
}

/// Where GLib and glibc read locale aliases.
pub(crate) const ALIAS_FILE: &str = "/usr/share/locale/locale.alias";

/// A `locale.alias` file as GLib reads it: comment and one-column lines
/// skipped, the first column ended by a space, tab or `:`, the first entry
/// for a name kept. A missing file is an empty table.
pub(crate) fn read_aliases(path: &Path) -> HashMap<String, String> {
    let mut table = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return table;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, rest)) = line.split_once([' ', '\t', ':']) else {
            continue;
        };
        let value = rest.trim_start_matches([' ', '\t']);
        let value = value.split([' ', '\t']).next().unwrap_or("");
        if !value.is_empty() {
            table
                .entry(name.to_string())
                .or_insert_with(|| value.to_string());
        }
    }
    table
}

fn unalias<'a>(mut lang: &'a str, aliases: &'a HashMap<String, String>) -> &'a str {
    for _ in 0..31 {
        match aliases.get(lang) {
            Some(next) if next != lang => lang = next,
            _ => break,
        }
    }
    lang
}

/// g_get_locale_variants: `ll_CC.cs@mod` exploded and recombined from the
/// most to the least specific (`ll_CC.cs@mod`, `ll_CC@mod`, `ll.cs@mod`,
/// `ll@mod`, `ll_CC.cs`, `ll_CC`, `ll.cs`, `ll`).
pub(crate) fn glib_locale_variants(locale: &str) -> Vec<String> {
    let us = locale.find('_');
    let dot = locale[us.unwrap_or(0)..]
        .find('.')
        .map(|i| i + us.unwrap_or(0));
    let at = locale[dot.or(us).unwrap_or(0)..]
        .find('@')
        .map(|i| i + dot.or(us).unwrap_or(0));
    let end = locale.len();
    let modifier = at.map(|a| &locale[a..]);
    let codeset = dot.map(|d| &locale[d..at.unwrap_or(end)]);
    let territory = us.map(|u| &locale[u..dot.or(at).unwrap_or(end)]);
    let language = &locale[..us.or(dot).or(at).unwrap_or(end)];
    let mut out = Vec::new();
    for i in (0..8u8).rev() {
        let parts = [(1, codeset), (2, territory), (4, modifier)];
        if parts
            .iter()
            .any(|&(bit, part)| i & bit != 0 && part.is_none())
        {
            continue;
        }
        let pick = |bit: u8, part: Option<&str>| {
            if i & bit != 0 {
                part.unwrap_or("").to_string()
            } else {
                String::new()
            }
        };
        out.push(format!(
            "{language}{}{}{}",
            pick(2, territory),
            pick(1, codeset),
            pick(4, modifier)
        ));
    }
    out
}

/// g_get_language_names: LANGUAGE, LC_ALL, LC_MESSAGES or LANG (the
/// first set), each `:`-separated entry unaliased and expanded to its
/// variants, then `C`.
pub(crate) fn glib_language_names(
    vars: &LocaleVars,
    aliases: &HashMap<String, String>,
) -> Vec<String> {
    let value = [&vars.language, &vars.lc_all, &vars.lc_messages, &vars.lang]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .find(|v| !v.is_empty())
        .unwrap_or("C");
    let mut out: Vec<String> = value
        .split(':')
        .flat_map(|l| glib_locale_variants(unalias(l, aliases)))
        .collect();
    out.push("C".into());
    out
}

/// glibc's `_nl_normalize_codeset`: the alphanumerics lowercased, `iso`
/// in front when they are all digits.
fn normalize_codeset(cs: &str) -> String {
    let alnum: String = cs
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if alnum.chars().all(|c| c.is_ascii_digit()) {
        format!("iso{alnum}")
    } else {
        alnum
    }
}

/// The catalog names glibc tries for one locale, most specific first
/// (`_nl_explode_name`, `_nl_make_l10nflist`): with and without the
/// territory, the codeset as given or normalized, and the modifier.
pub(crate) fn gettext_variants(locale: &str) -> Vec<String> {
    let lang_end = locale.find(['_', '@', '.']).unwrap_or(locale.len());
    if lang_end == 0 {
        return Vec::new();
    }
    let language = &locale[..lang_end];
    let mut rest = &locale[lang_end..];
    let mut take = |sep: char, stops: &[char]| -> Option<String> {
        let r = rest.strip_prefix(sep)?;
        let end = r.find(stops).unwrap_or(r.len());
        rest = &r[end..];
        Some(r[..end].to_string())
    };
    let territory = take('_', &['.', '@']).filter(|t| !t.is_empty());
    let codeset = take('.', &['@']).filter(|c| !c.is_empty());
    let modifier = take('@', &[]).filter(|m| !m.is_empty());
    let norm = codeset
        .as_deref()
        .map(normalize_codeset)
        .filter(|n| Some(n) != codeset.as_ref());
    let mut out = Vec::new();
    for i in (0..16u8).rev() {
        let parts = [(1, &norm), (2, &codeset), (4, &territory), (8, &modifier)];
        if parts.iter().any(|(bit, p)| i & bit != 0 && p.is_none()) || (i & 3 == 3) {
            continue;
        }
        let pick = |bit: u8, sep: &str, p: &Option<String>| match p {
            Some(v) if i & bit != 0 => format!("{sep}{v}"),
            _ => String::new(),
        };
        out.push(format!(
            "{language}{}{}{}{}",
            pick(4, "_", &territory),
            pick(2, ".", &codeset),
            pick(1, ".", &norm),
            pick(8, "@", &modifier)
        ));
    }
    out
}

/// The locales glibc's gettext tries, in order, each expanded by
/// [`gettext_variants`]: none when the LC_MESSAGES locale is C or POSIX;
/// else LANGUAGE's entries (up to a `C` or `POSIX` one) when it is set,
/// else the LC_MESSAGES locale.
pub(crate) fn gettext_languages(
    vars: &LocaleVars,
    aliases: &HashMap<String, String>,
) -> Vec<String> {
    let locale = vars.messages_locale();
    if locale == "C" || locale == "POSIX" {
        return Vec::new();
    }
    let list = vars
        .language
        .as_deref()
        .filter(|l| !l.is_empty())
        .unwrap_or(locale);
    let mut out = Vec::new();
    for l in list.split(':').filter(|l| !l.is_empty()) {
        if l == "C" || l == "POSIX" {
            break;
        }
        out.extend(gettext_variants(unalias(l, aliases)));
    }
    out
}

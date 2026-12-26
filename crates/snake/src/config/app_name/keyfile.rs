//! The part of GLib's `GKeyFile` an app's `.desktop` name needs, with
//! GLib's rules: what makes a file unloadable, which duplicate wins, value
//! escapes, booleans and localized strings.

use std::collections::HashMap;

/// A loaded key file: its groups (duplicates merged, the last value of a
/// key wins) and the first group's name.
#[derive(Debug, Default)]
pub(crate) struct KeyFile {
    start_group: String,
    groups: HashMap<String, HashMap<String, Vec<u8>>>,
}

fn is_space(b: u8) -> bool {
    // g_ascii_isspace
    matches!(b, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

fn trim_start(mut s: &[u8]) -> &[u8] {
    while let [b, rest @ ..] = s {
        if !is_space(*b) {
            break;
        }
        s = rest;
    }
    s
}

fn trim_end(mut s: &[u8]) -> &[u8] {
    while let [rest @ .., b] = s {
        if !is_space(*b) {
            break;
        }
        s = rest;
    }
    s
}

/// The name of a group line (`[name]`, spaces or tabs allowed after the
/// `]`), None when GLib refuses it.
fn group_name(line: &[u8]) -> Option<String> {
    let close = line.iter().position(|&b| b == b']')?;
    if !line[close + 1..].iter().all(|&b| b == b' ' || b == b'\t') {
        return None;
    }
    let name = &line[1..close];
    let valid = !name.is_empty() && !name.iter().any(|&b| b == b'[' || b.is_ascii_control());
    valid.then(|| String::from_utf8_lossy(name).into_owned())
}

/// g_key_file_is_key_name: no empty key, no leading or trailing space, and
/// an optional `[locale]` of alphanumerics and `-_.@` closing the key.
fn is_key_name(key: &str) -> bool {
    let base_end = key.find(['[', ']']).unwrap_or(key.len());
    let base = &key[..base_end];
    if base.is_empty() || base.starts_with(' ') || base.ends_with(' ') {
        return false;
    }
    let rest = &key[base_end..];
    if rest.is_empty() {
        return true;
    }
    let Some(locale) = rest.strip_prefix('[') else {
        return false;
    };
    let end = locale
        .find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '@')))
        .unwrap_or(locale.len());
    &locale[end..] == "]"
}

impl KeyFile {
    /// Loads `data` as GLib does, None where GLib fails to load it (a line
    /// that is no comment, group or `key=value`, a key before any group, an
    /// invalid group or key name).
    pub(crate) fn parse(data: &[u8]) -> Option<KeyFile> {
        let mut kf = KeyFile::default();
        let mut current: Option<String> = None;
        let mut lines = data.split(|&b| b == b'\n').peekable();
        while let Some(raw) = lines.next() {
            // A `\r` is dropped only before a `\n`.
            let raw = match lines.peek() {
                Some(_) => raw.strip_suffix(b"\r").unwrap_or(raw),
                None => raw,
            };
            let line = trim_start(raw);
            if line.is_empty() || line[0] == b'#' {
                continue;
            }
            if line[0] == b'[' {
                let name = group_name(line)?;
                if current.is_none() {
                    kf.start_group = name.clone();
                }
                kf.groups.entry(name.clone()).or_default();
                current = Some(name);
                continue;
            }
            let eq = line.iter().position(|&b| b == b'=').filter(|&i| i > 0)?;
            let key = std::str::from_utf8(trim_end(&line[..eq]))
                .ok()
                .filter(|k| is_key_name(k))?;
            let group = kf.groups.get_mut(current.as_ref()?)?;
            group.insert(key.to_string(), trim_start(&line[eq + 1..]).to_vec());
        }
        Some(kf)
    }

    /// The first group's name (empty for a file with no group).
    pub(crate) fn start_group(&self) -> &str {
        &self.start_group
    }

    fn raw(&self, group: &str, key: &str) -> Option<&[u8]> {
        self.groups.get(group)?.get(key).map(Vec::as_slice)
    }

    /// g_key_file_get_string: valid UTF-8 with the escapes `\s \n \t \r
    /// \\` undone; any other escape, or a trailing `\`, is an error (None).
    pub(crate) fn string(&self, group: &str, key: &str) -> Option<String> {
        let value = std::str::from_utf8(self.raw(group, key)?).ok()?;
        let mut out = String::with_capacity(value.len());
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            out.push(match chars.next()? {
                's' => ' ',
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                '\\' => '\\',
                _ => return None,
            });
        }
        Some(out)
    }

    /// g_key_file_get_boolean, an error read as false: `true` or `1`,
    /// trailing whitespace ignored.
    pub(crate) fn boolean(&self, group: &str, key: &str) -> bool {
        self.raw(group, key)
            .map(trim_end)
            .is_some_and(|v| v == b"true" || v == b"1")
    }

    /// g_key_file_get_locale_string with the system's languages: the first
    /// of `key[lang]` for `languages` in order that reads, else `fallback`
    /// on the untranslated value (Ubuntu's GLib translates it with gettext
    /// there), else the untranslated value.
    pub(crate) fn locale_string(
        &self,
        group: &str,
        key: &str,
        languages: &[String],
        fallback: impl FnOnce(&str) -> Option<String>,
    ) -> Option<String> {
        if let Some(v) = languages
            .iter()
            .find_map(|l| self.string(group, &format!("{key}[{l}]")))
        {
            return Some(v);
        }
        let value = self.string(group, key)?;
        Some(fallback(&value).unwrap_or(value))
    }
}

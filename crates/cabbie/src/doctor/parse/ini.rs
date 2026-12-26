//! A reader for INI-style files: libinput `.quirks` files, systemd unit
//! files and Firefox's `profiles.ini`.
//!
//! All three share `[Section]` headers and `Key=Value` lines (libinput's
//! "Device quirks" documentation; systemd.syntax(7)). Lines starting with
//! `#` or `;` are comments. For quirks, keys starting with `Match` select
//! devices and every other key applies to them; libinput reads the
//! `.quirks` files of its data directory in filename order, then
//! `/etc/libinput/local-overrides.quirks`, and the last matching section
//! wins for each property.

/// One `[section]` of a file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Section {
    pub name: String,
    /// The `Key=Value` lines, in order, with surrounding spaces trimmed.
    pub entries: Vec<(String, String)>,
}

impl Section {
    /// The value of the last entry with this key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Every value of `key`, in order.
    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        self.entries
            .iter()
            .filter(move |(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// The `Match*` entries.
    pub fn matches(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .filter(|(k, _)| k.starts_with("Match"))
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Parses a file. Entries before the first header and lines that
/// are neither a header nor `Key=Value` are ignored.
pub fn parse(text: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push(Section {
                name: name.to_owned(),
                entries: Vec::new(),
            });
        } else if let (Some(section), Some((k, v))) = (sections.last_mut(), line.split_once('=')) {
            section
                .entries
                .push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_entries_and_comments() {
        let text = "stray=1\n# c\n; c\n[One]\nMatchName = cabbie keyboard \nAttrX=a=b\n\n[Two]\nnot an entry\nModelY=1\nModelY=2\n";
        let s = parse(text);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "One");
        assert_eq!(
            s[0].entries,
            vec![
                ("MatchName".into(), "cabbie keyboard".into()),
                ("AttrX".into(), "a=b".into())
            ]
        );
        assert_eq!(
            s[0].matches().collect::<Vec<_>>(),
            [("MatchName", "cabbie keyboard")]
        );
        assert_eq!(s[1].get("ModelY"), Some("2"));
        assert_eq!(s[1].get("Missing"), None);
        assert_eq!(s[1].all("ModelY").collect::<Vec<_>>(), ["1", "2"]);
        assert_eq!(parse(""), vec![]);
        assert_eq!(parse("[Empty]")[0].entries, vec![]);
    }
}

//! The GVariant text format `gsettings get` prints, for the two shapes
//! doctor reads: a string (`'x'`) and an array of strings (`['a', 'b']`,
//! `@as []`).

/// Parses a GVariant string. `None` if `text` is not exactly one string.
pub fn string(text: &str) -> Option<String> {
    let (value, rest) = quoted(text.trim())?;
    rest.trim().is_empty().then_some(value)
}

/// Parses a GVariant array of strings, typed (`@as [...]`) or not.
pub fn strings(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let text = text.strip_prefix("@as").map_or(text, str::trim_start);
    let mut rest = text.strip_prefix('[')?.trim_start();
    let mut items = Vec::new();
    if let Some(after) = rest.strip_prefix(']') {
        return after.trim().is_empty().then_some(items);
    }
    loop {
        let (item, after) = quoted(rest)?;
        items.push(item);
        let after = after.trim_start();
        if let Some(after) = after.strip_prefix(']') {
            return after.trim().is_empty().then_some(items);
        }
        rest = after.strip_prefix(',')?.trim_start();
    }
}

/// Splits a leading `'...'` or `"..."` string off `text`, decoding
/// backslash escapes.
fn quoted(text: &str) -> Option<(String, &str)> {
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let body = &text[1..];
    let mut value = String::new();
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == quote {
            return Some((value, &body[i + 1..]));
        }
        if c != '\\' {
            value.push(c);
            continue;
        }
        let (_, escaped) = chars.next()?;
        value.push(match escaped {
            'n' => '\n',
            't' => '\t',
            other => other,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_in_both_quote_styles() {
        assert_eq!(string("''\n").as_deref(), Some(""));
        assert_eq!(string("'Super_L'").as_deref(), Some("Super_L"));
        assert_eq!(string("\"it's\"").as_deref(), Some("it's"));
        assert_eq!(string(r"'a\'b\\c\n'").as_deref(), Some("a'b\\c\n"));
    }

    #[test]
    fn malformed_strings() {
        for bad in ["", "x", "'open", "'a' 'b'", "['a']", "'a\\"] {
            assert_eq!(string(bad), None, "{bad}");
        }
    }

    #[test]
    fn arrays() {
        assert_eq!(strings("@as []\n"), Some(vec![]));
        assert_eq!(strings("[]"), Some(vec![]));
        assert_eq!(
            strings("['<Shift><Control>space']").unwrap(),
            ["<Shift><Control>space"]
        );
        assert_eq!(
            strings("['ctrl:nocaps', \"altwin:swap_alt_win\"]").unwrap(),
            ["ctrl:nocaps", "altwin:swap_alt_win"]
        );
        assert_eq!(strings(" [ 'a' , 'b' ] ").unwrap(), ["a", "b"]);
        assert_eq!(strings("['a,b']").unwrap(), ["a,b"]);
    }

    #[test]
    fn malformed_arrays() {
        for bad in [
            "",
            "''",
            "['a'",
            "['a' 'b']",
            "['a',]",
            "[a]",
            "[] x",
            "['a'] x",
            "@as",
        ] {
            assert_eq!(strings(bad), None, "{bad}");
        }
    }
}

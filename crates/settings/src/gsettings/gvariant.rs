//! Pure GVariant text parser and formatter for `gsettings` (`b`, `i`, `s`, `as`, `aa{ss}`).

use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail};

use super::parser::Parser;

/// Parses a GVariant boolean (`true` or `false`).
pub fn parse_bool(raw: &str) -> Result<bool> {
    match raw.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => bail!("invalid GVariant bool: {other:?}"),
    }
}

/// Formats a boolean for `gsettings set`.
pub fn format_bool(value: bool) -> String {
    if value { "true" } else { "false" }.to_owned()
}

/// Parses a GVariant 32-bit integer (handles optional `int32 ` annotation).
pub fn parse_i32(raw: &str) -> Result<i32> {
    let trimmed = raw.trim();
    let num = trimmed.strip_prefix("int32 ").unwrap_or(trimmed).trim();
    num.parse::<i32>()
        .map_err(|e| anyhow!("invalid GVariant int32 {raw:?}: {e}"))
}

/// Formats an `i32` for `gsettings set`.
pub fn format_i32(value: i32) -> String {
    value.to_string()
}

/// Parses a single GVariant quoted string (`'...'` or `"..."`).
pub fn parse_string(raw: &str) -> Result<String> {
    let mut parser = Parser::new(raw);
    let value = parser.parse_string()?;
    parser.expect_eof()?;
    Ok(value)
}

/// Formats a GVariant single-quoted string with proper backslash and quote escaping.
pub fn format_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// Parses a GVariant string array (`as`), including `@as []`.
pub fn parse_strv(raw: &str) -> Result<Vec<String>> {
    let mut parser = Parser::new(raw);
    let items = parser.parse_strv()?;
    parser.expect_eof()?;
    Ok(items)
}

/// Formats a GVariant string array (`as`).
pub fn format_strv(values: &[String]) -> String {
    if values.is_empty() {
        return "@as []".to_owned();
    }
    let mut out = String::from("[");
    for (idx, item) in values.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push_str(&format_string(item));
    }
    out.push(']');
    out
}

/// Parses a GVariant array of string-to-string dictionaries (`aa{ss}`), including `@aa{ss} []`.
pub fn parse_dict_array(raw: &str) -> Result<Vec<BTreeMap<String, String>>> {
    let mut parser = Parser::new(raw);
    let dicts = parser.parse_dict_array()?;
    parser.expect_eof()?;
    Ok(dicts)
}

/// Formats a GVariant array of string-to-string dictionaries (`aa{ss}`).
pub fn format_dict_array(dicts: &[BTreeMap<String, String>]) -> String {
    if dicts.is_empty() {
        return "@aa{ss} []".to_owned();
    }
    let mut out = String::from("[");
    for (idx, dict) in dicts.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push('{');
        for (k_idx, (k, v)) in dict.iter().enumerate() {
            if k_idx > 0 {
                out.push_str(", ");
            }
            out.push_str(&format_string(k));
            out.push_str(": ");
            out.push_str(&format_string(v));
        }
        out.push('}');
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_primitives() {
        assert!(parse_bool("true\n").unwrap());
        assert!(!parse_bool("false").unwrap());
        assert!(parse_bool("yes").is_err());
        assert_eq!(format_bool(true), "true");
        assert_eq!(format_bool(false), "false");

        assert_eq!(parse_i32("88\n").unwrap(), 88);
        assert_eq!(parse_i32("int32 100").unwrap(), 100);
        assert!(parse_i32("abc").is_err());
        assert_eq!(format_i32(42), "42");
    }

    #[test]
    fn round_trips_strings_with_escapes() {
        let original = "Bob's \\path\twith\n\"quotes\"";
        let encoded = format_string(original);
        assert_eq!(parse_string(&encoded).unwrap(), original);
        assert_eq!(
            parse_string("\"double 'quoted'\"").unwrap(),
            "double 'quoted'"
        );
        assert_eq!(parse_string("'\\u0041'").unwrap(), "A");
        assert!(parse_string("'unterminated").is_err());
    }

    #[test]
    fn round_trips_strv_and_empty_typed() {
        assert_eq!(parse_strv("@as []").unwrap(), Vec::<String>::new());
        assert_eq!(parse_strv("[]").unwrap(), Vec::<String>::new());
        assert_eq!(format_strv(&[]), "@as []");

        let values = vec![
            "<Control><Alt><Super>q".to_owned(),
            "it's\\tricky".to_owned(),
        ];
        let encoded = format_strv(&values);
        assert_eq!(parse_strv(&encoded).unwrap(), values);
    }

    #[test]
    fn round_trips_dict_arrays_arbitrary_order() {
        assert_eq!(parse_dict_array("@aa{ss} []").unwrap(), Vec::new());
        assert_eq!(format_dict_array(&[]), "@aa{ss} []");

        let raw = "[{'view': 'fan', 'path': '/home/bob/Bob\\'s Docs', 'custom': 'keep'}, {'path': 'xdg:download'}]";
        let parsed = parse_dict_array(raw).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].get("path").unwrap(), "/home/bob/Bob's Docs");
        assert_eq!(parsed[0].get("custom").unwrap(), "keep");
        assert_eq!(parsed[1].get("path").unwrap(), "xdg:download");

        let encoded = format_dict_array(&parsed);
        assert_eq!(parse_dict_array(&encoded).unwrap(), parsed);
    }

    #[test]
    fn handles_trailing_backslash_and_rejects_malformed_inputs() {
        let escaped = format_string("trailing\\");
        assert_eq!(escaped, "'trailing\\\\'");
        assert_eq!(parse_string(&escaped).unwrap(), "trailing\\");

        assert_eq!(parse_dict_array("[{}]").unwrap(), vec![BTreeMap::new()]);
        assert_eq!(parse_strv("['a',]").unwrap(), vec!["a"]);
        assert!(parse_strv("@as ['a'").is_err());
        assert!(parse_dict_array("[{'a': 'b'").is_err());
        assert!(parse_string("'a' trailing").is_err());
    }
}

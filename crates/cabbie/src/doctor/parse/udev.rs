//! A reader for udev rules files, as far as doctor needs one.
//!
//! Syntax from udev(7): one rule per line, a trailing backslash continues
//! the line, lines starting with `#` are comments, and a rule is a
//! comma-separated list of `KEY[{attr}] OP "value"` pairs where OP is one
//! of `==`, `!=`, `=`, `+=`, `-=` and `:=`. A value may carry an `e`
//! (escaped) or `s` (string) prefix before its opening quote.

/// One `KEY OP "value"` pair of a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    /// The key including any `{attr}` part, for example `ATTRS{name}`.
    pub key: String,
    pub op: String,
    pub value: String,
}

impl Pair {
    /// Whether this pair is a match (`==` or `!=`) rather than an action.
    pub fn is_match(&self) -> bool {
        self.op == "==" || self.op == "!="
    }
}

/// A parsed rule and the line it starts on (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub line: usize,
    pub pairs: Vec<Pair>,
}

impl Rule {
    /// The first pair with this key and one of these operators.
    pub fn find(&self, key: &str, ops: &[&str]) -> Option<&Pair> {
        self.pairs
            .iter()
            .find(|p| p.key == key && ops.contains(&p.op.as_str()))
    }
}

/// Parses a rules file. Lines that do not parse are skipped, as udev
/// skips them (it logs and ignores invalid rules).
pub fn parse(text: &str) -> Vec<Rule> {
    let mut rules = Vec::new();
    let mut pending = String::new();
    let mut start = 0;
    for (i, raw) in text.lines().enumerate() {
        if pending.is_empty() {
            start = i + 1;
            if raw.trim_start().starts_with('#') {
                continue;
            }
        }
        if let Some(head) = raw.strip_suffix('\\') {
            pending.push_str(head);
            continue;
        }
        pending.push_str(raw);
        if let Some(pairs) = parse_line(&pending) {
            rules.push(Rule { line: start, pairs });
        }
        pending.clear();
    }
    rules
}

/// Parses one logical line into pairs; `None` for blank or invalid lines.
fn parse_line(line: &str) -> Option<Vec<Pair>> {
    let mut pairs = Vec::new();
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        let key_end = key_len(rest)?;
        let key = rest[..key_end].to_owned();
        if key.is_empty() {
            return None;
        }
        rest = rest[key_end..].trim_start();
        let op = ["==", "!=", "+=", "-=", ":=", "="]
            .into_iter()
            .find(|op| rest.starts_with(op))?;
        rest = rest[op.len()..].trim_start();
        rest = rest
            .strip_prefix(['e', 's'])
            .filter(|r| r.starts_with('"'))
            .unwrap_or(rest);
        let (value, after) = quoted(rest)?;
        pairs.push(Pair {
            key,
            op: op.to_owned(),
            value,
        });
        rest = after.trim_start();
        match rest.strip_prefix(',') {
            Some(r) => rest = r.trim_start(),
            None if rest.is_empty() => {}
            None => return None,
        }
    }
    (!pairs.is_empty()).then_some(pairs)
}

/// Length of the key at the start of `text`: up to the operator or
/// whitespace, with anything inside `{...}` (an attribute name, which may
/// hold `-` or `:`) taken literally.
fn key_len(text: &str) -> Option<usize> {
    let mut in_attr = false;
    for (i, c) in text.char_indices() {
        match c {
            '{' if !in_attr => in_attr = true,
            '}' if in_attr => in_attr = false,
            _ if in_attr => {}
            '=' | '!' | '+' | '-' | ':' => return Some(i),
            _ if c.is_whitespace() => return Some(i),
            _ => {}
        }
    }
    None
}

/// Splits a leading `"value"` off `text`, honoring `\"` escapes.
fn quoted(text: &str) -> Option<(String, &str)> {
    let body = text.strip_prefix('"')?;
    let mut value = String::new();
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((value, &body[i + 1..])),
            '\\' => match chars.next() {
                Some((_, '"')) => value.push('"'),
                Some((_, other)) => {
                    value.push('\\');
                    value.push(other);
                }
                None => return None,
            },
            _ => value.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(key: &str, op: &str, value: &str) -> Pair {
        Pair {
            key: key.into(),
            op: op.into(),
            value: value.into(),
        }
    }

    #[test]
    fn parses_pairs_and_line_numbers() {
        let rules = parse("# comment\n\nSUBSYSTEM==\"input\", GROUP=\"input\", TAG+=\"uaccess\"\n");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].line, 3);
        assert_eq!(
            rules[0].pairs,
            vec![
                pair("SUBSYSTEM", "==", "input"),
                pair("GROUP", "=", "input"),
                pair("TAG", "+=", "uaccess"),
            ]
        );
        assert!(rules[0].pairs[0].is_match());
        assert!(!rules[0].pairs[1].is_match());
    }

    #[test]
    fn every_operator_and_attribute_keys() {
        let rules = parse(r#"ATTRS{name}!="x*",MODE:="0660",TAG-="seat",ENV{A}="1",KERNEL=="k""#);
        let ops: Vec<_> = rules[0].pairs.iter().map(|p| p.op.as_str()).collect();
        assert_eq!(ops, ["!=", ":=", "-=", "=", "=="]);
        assert_eq!(rules[0].pairs[0].key, "ATTRS{name}");
        assert_eq!(rules[0].find("MODE", &["=", ":="]).unwrap().value, "0660");
        assert_eq!(rules[0].find("MODE", &["="]), None);
        let rules = parse(r#"ENV{ID_A-B:C}=="1""#);
        assert_eq!(rules[0].pairs[0].key, "ENV{ID_A-B:C}");
    }

    #[test]
    fn continuation_lines_join_and_keep_the_first_line_number() {
        let rules = parse("# x\nKERNEL==\"uinput\", \\\n  GROUP=\"input\"\nSUBSYSTEM==\"a\"");
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].line, 2);
        assert_eq!(rules[0].pairs.len(), 2);
        assert_eq!(rules[1].line, 4);
    }

    #[test]
    fn escapes_and_value_prefixes() {
        let rules = parse(r#"PROGRAM==e"a\"b\n", RUN+=s"x""#);
        assert_eq!(rules[0].pairs[0].value, "a\"b\\n");
        assert_eq!(rules[0].pairs[1].value, "x");
    }

    #[test]
    fn whitespace_around_operators_is_allowed() {
        let rules = parse("  SUBSYSTEM == \"input\" ,GROUP= \"input\"  ");
        assert_eq!(rules[0].pairs.len(), 2);
    }

    #[test]
    fn invalid_lines_are_skipped() {
        for bad in [
            "SUBSYSTEM==input",
            "SUBSYSTEM==\"input",
            "SUBSYSTEM \"input\"",
            "==\"input\"",
            "SUBSYSTEM==\"a\" GROUP=\"b\"",
            "SUBSYSTEM==\"a\\",
        ] {
            assert_eq!(parse(bad), vec![], "{bad}");
        }
        // A bad line does not take its neighbours with it.
        assert_eq!(parse("bogus\nKERNEL==\"uinput\"").len(), 1);
    }

    #[test]
    fn indented_comments_and_trailing_comma() {
        assert_eq!(parse("   # GROUP=\"input\""), vec![]);
        assert_eq!(parse("KERNEL==\"uinput\",").len(), 1);
    }
}

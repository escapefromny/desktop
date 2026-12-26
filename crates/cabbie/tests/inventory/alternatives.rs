//! Splits a pattern into its top-level alternatives, for
//! inventory_groups.rs.

/// `pattern`'s top-level `|` alternatives, as group_rules.py's `split_top`
/// finds them: not inside `(…)` or `[…]`, and not escaped.
pub fn split_top(pattern: &str) -> Vec<String> {
    let b = pattern.as_bytes();
    let (mut out, mut start, mut depth, mut class, mut i) = (Vec::new(), 0, 0i32, false, 0);
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b']' if class => class = false,
            _ if class => {}
            b'[' => {
                class = true;
                // A `]` first in the class is literal.
                if b.get(i + 1) == Some(&b'^') {
                    i += 1;
                }
                if b.get(i + 1) == Some(&b']') {
                    i += 1;
                }
            }
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                assert!(depth >= 0, "unbalanced `)` in pattern `{pattern}`");
            }
            b'|' if depth == 0 => {
                out.push(pattern[start..i].to_owned());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    assert!(depth == 0 && !class, "unbalanced pattern `{pattern}`");
    out.push(pattern[start..].to_owned());
    out
}

#[cfg(test)]
mod tests {
    use super::split_top;

    #[test]
    fn split_top_splits_only_top_level_alternatives() {
        assert_eq!(split_top("a|b|c"), ["a", "b", "c"]);
        assert_eq!(split_top("a"), ["a"]);
        assert_eq!(split_top(""), [""]);
        assert_eq!(split_top("(a|b)c|d"), ["(a|b)c", "d"]);
        assert_eq!(split_top("a\\|b|c"), ["a\\|b", "c"]);
        assert_eq!(split_top("[|]x|y"), ["[|]x", "y"]);
        assert_eq!(split_top("[]|]x|y"), ["[]|]x", "y"]);
        assert_eq!(split_top("[^]|]x|y"), ["[^]|]x", "y"]);
        assert_eq!(split_top("[(]|y"), ["[(]", "y"]);
        assert_eq!(split_top("a|"), ["a", ""]);
    }

    #[test]
    #[should_panic(expected = "unbalanced")]
    fn split_top_refuses_an_open_group() {
        split_top("(a|b");
    }

    #[test]
    #[should_panic(expected = "unbalanced")]
    fn split_top_refuses_a_stray_close() {
        split_top("a)|b");
    }

    #[test]
    #[should_panic(expected = "unbalanced")]
    fn split_top_refuses_an_open_class() {
        split_top("[a|b");
    }
}

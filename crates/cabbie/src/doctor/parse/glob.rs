//! fnmatch(3)-style globs, as libinput uses for `MatchName`.

/// Shell-style matching without flags: `*`, `?`, `[...]` classes
/// (with `!` or `^` negation and `a-z` ranges) and `\` escapes.
pub fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_at(&p, &t)
}

fn glob_at(p: &[char], t: &[char]) -> bool {
    match p.first() {
        None => t.is_empty(),
        Some('*') => (0..=t.len()).any(|skip| glob_at(&p[1..], &t[skip..])),
        Some('?') => !t.is_empty() && glob_at(&p[1..], &t[1..]),
        Some('[') => match (class(&p[1..], t.first().copied()), t.is_empty()) {
            (Some((true, used)), false) => glob_at(&p[1 + used..], &t[1..]),
            (Some(_), _) => false,
            // An unterminated `[` matches itself.
            (None, _) => t.first() == Some(&'[') && glob_at(&p[1..], &t[1..]),
        },
        Some('\\') if p.len() > 1 => t.first() == Some(&p[1]) && glob_at(&p[2..], &t[1..]),
        Some(c) => t.first() == Some(c) && glob_at(&p[1..], &t[1..]),
    }
}

/// Matches `c` against the class body `p` (after `[`). Returns whether it
/// matched and how many pattern chars the class used, including `]`.
fn class(p: &[char], c: Option<char>) -> Option<(bool, usize)> {
    let negate = matches!(p.first(), Some('!' | '^'));
    let mut i = usize::from(negate);
    let mut hit = false;
    let mut first = true;
    while i < p.len() {
        if p[i] == ']' && !first {
            return Some((hit != negate, i + 1));
        }
        first = false;
        let lo = p[i];
        if i + 2 < p.len() && p[i + 1] == '-' && p[i + 2] != ']' {
            hit |= c.is_some_and(|c| lo <= c && c <= p[i + 2]);
            i += 3;
        } else {
            hit |= c == Some(lo);
            i += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_literals_and_wildcards() {
        assert!(glob("cabbie keyboard", "cabbie keyboard"));
        assert!(!glob("cabbie keyboard", "cabbie keyboard2"));
        assert!(!glob("cabbie keyboard", "cabbie"));
        assert!(glob("cabbie*", "cabbie keyboard"));
        assert!(glob("*keyboard", "cabbie keyboard"));
        assert!(glob("*", ""));
        assert!(glob("c?bbie*", "cabbie x"));
        assert!(!glob("?", ""));
        assert!(glob("a*b*c", "aXXbYYc"));
        assert!(!glob("a*b*c", "aXXbYY"));
        assert!(glob("", ""));
        assert!(!glob("", "x"));
    }

    #[test]
    fn glob_classes_and_escapes() {
        assert!(glob("[ck]abbie", "cabbie"));
        assert!(!glob("[!c]abbie", "cabbie"));
        assert!(glob("[^x]abbie", "cabbie"));
        assert!(glob("[a-d]abbie", "cabbie"));
        assert!(!glob("[d-z]abbie", "cabbie"));
        assert!(glob("[]]", "]"));
        assert!(glob("[a-]", "-"));
        assert!(glob("\\*", "*"));
        assert!(!glob("\\*", "x"));
        assert!(glob("[abc", "[abc"));
        assert!(!glob("[abc", "a"));
        assert!(!glob("[a]", ""));
    }
}

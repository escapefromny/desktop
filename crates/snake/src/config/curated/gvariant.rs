//! Telling GVariant text apart from a plain target (M1-3, M1-7).
//!
//! A curated item's `target` is the action's parameter as plain text
//! (`pdf`, `5`, `true`). Text in GVariant's own syntax would reach the app
//! quoted, or not parse as the parameter's type, so the reader refuses it.
//! Only what really is GVariant syntax is refused:
//! - a fully quoted string: `'pdf'`, `"pdf"`;
//! - a type word followed by a value of that type: `int32 5`,
//!   `double 1.5`, `boolean true`, `string 'x'`;
//! - a type annotation followed by a value of that type: `@s 'x'`,
//!   `@i 5`, `@as ['a']`.
//!
//! Plain text that only starts like it (`@here`, `double click`,
//! `uint32 port`, `'a' and 'b'`) is a string target, and is kept.

/// GVariant's type words, with the type each stands for.
const TYPE_WORDS: &[(&str, &str)] = &[
    ("boolean", "b"),
    ("byte", "y"),
    ("int16", "n"),
    ("uint16", "q"),
    ("int32", "i"),
    ("uint32", "u"),
    ("handle", "h"),
    ("int64", "x"),
    ("uint64", "t"),
    ("double", "d"),
    ("string", "s"),
    ("objectpath", "o"),
    ("signature", "g"),
];

/// Whether `text` is GVariant text for a value, rather than plain text.
pub(crate) fn is_gvariant_text(text: &str) -> bool {
    if is_quoted(text) {
        return true;
    }
    let Some((head, value)) = text.split_once(char::is_whitespace) else {
        return false;
    };
    let value = value.trim_start();
    let sig = match head.strip_prefix('@') {
        Some(sig) if is_one_type(sig) => sig,
        Some(_) => return false,
        None => match TYPE_WORDS.iter().find(|(word, _)| *word == head) {
            Some((_, sig)) => sig,
            None => return false,
        },
    };
    fits(sig, value)
}

/// One string literal, quote to matching quote, with no unescaped quote
/// of its kind inside.
fn is_quoted(text: &str) -> bool {
    let Some(q) = text.chars().next().filter(|c| *c == '\'' || *c == '"') else {
        return false;
    };
    if text.len() < 2 || !text.ends_with(q) {
        return false;
    }
    let mut escaped = false;
    for c in text[1..text.len() - 1].chars() {
        match c {
            '\\' if !escaped => escaped = true,
            c if c == q && !escaped => return false,
            _ => escaped = false,
        }
    }
    !escaped
}

/// Whether `value` is GVariant text for a value of the type `sig`. Basic
/// types are checked fully; containers by their opening bracket.
fn fits(sig: &str, value: &str) -> bool {
    match sig {
        "b" => value == "true" || value == "false",
        "y" => int(value).is_some_and(|n| (0..=u8::MAX as i128).contains(&n)),
        "n" => int(value).is_some_and(|n| (i16::MIN as i128..=i16::MAX as i128).contains(&n)),
        "q" => int(value).is_some_and(|n| (0..=u16::MAX as i128).contains(&n)),
        "i" | "h" => int(value).is_some_and(|n| (i32::MIN as i128..=i32::MAX as i128).contains(&n)),
        "u" => int(value).is_some_and(|n| (0..=u32::MAX as i128).contains(&n)),
        "x" => int(value).is_some_and(|n| (i64::MIN as i128..=i64::MAX as i128).contains(&n)),
        "t" => int(value).is_some_and(|n| (0..=u64::MAX as i128).contains(&n)),
        "d" => value.parse::<f64>().is_ok(),
        "s" | "o" | "g" => is_quoted(value),
        "v" => value.starts_with('<'),
        _ if sig.starts_with('m') => value == "nothing" || value.starts_with("just ") || fits(&sig[1..], value),
        _ if sig.starts_with("a{") => value.starts_with('{') || value.starts_with('['),
        _ if sig.starts_with('a') => value.starts_with('['),
        _ if sig.starts_with('(') => value.starts_with('('),
        _ => false,
    }
}

/// A GVariant integer: decimal, `0x` hex or `0` octal, with an optional
/// sign.
fn int(text: &str) -> Option<i128> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (radix, digits) = if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        (16, hex)
    } else if digits.len() > 1 && digits.starts_with('0') {
        (8, &digits[1..])
    } else {
        (10, digits)
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let n = i128::from_str_radix(digits, radix).ok()?;
    Some(if negative { -n } else { n })
}

/// Whether `sig` is exactly one complete GVariant type.
fn is_one_type(sig: &str) -> bool {
    one_type(sig.as_bytes(), 0) == Some(sig.len())
}

/// The end of the one complete type starting at `i`.
fn one_type(sig: &[u8], i: usize) -> Option<usize> {
    match *sig.get(i)? {
        b'b' | b'y' | b'n' | b'q' | b'i' | b'u' | b'x' | b't' | b'h' | b'd' | b's' | b'o' | b'g' | b'v' => Some(i + 1),
        b'm' => one_type(sig, i + 1),
        b'a' if sig.get(i + 1) == Some(&b'{') => {
            let key = one_type(sig, i + 2)?;
            let end = one_type(sig, key)?;
            (sig.get(end) == Some(&b'}')).then_some(end + 1)
        }
        b'a' => one_type(sig, i + 1),
        b'(' => {
            let mut j = i + 1;
            while *sig.get(j)? != b')' {
                j = one_type(sig, j)?;
            }
            Some(j + 1)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gvariant_text_for_a_value_is_recognized() {
        for text in [
            "'pdf'", "\"pdf\"", "''", "'it\\'s'", "int32 5", "int32 -5", "uint64 7", "byte 0x41", "int16 010",
            "double 1.5", "double -2", "double 1e3", "boolean true", "boolean false", "string 'x'",
            "objectpath '/a'", "handle 3", "@s 'x'", "@i 5", "@b true", "@as ['a']", "@a{sv} {}",
            "@(ii) (1, 2)", "@ms nothing", "@mi just 5", "@mi 5", "@v <5>", "int32  5",
        ] {
            assert!(is_gvariant_text(text), "{text:?} not recognized");
        }
    }

    #[test]
    fn plain_text_that_only_starts_like_gvariant_is_not() {
        for text in [
            "pdf", "5", "true", "", "'", "\"", "int32", "it's", "a 'b'", "'a' and 'b'", "'a\\'", "\"x", "@here",
            "@channel", "@ here", "@", "@s", "@as soon as", "@u later", "@you there", "@s hello", "@i five",
            "double click", "uint32 port", "int32 five", "byte me", "boolean maybe", "string theory",
            "uint32 -1", "byte 256", "int16 0x8000", "int32 0x", "int32 08", "Int32 5", "@(ii 5",
            "@a{s} {}", "@mi maybe",
        ] {
            assert!(!is_gvariant_text(text), "{text:?} taken for GVariant");
        }
    }

    #[test]
    fn one_type_takes_exactly_one_complete_type() {
        for sig in ["s", "as", "a{sv}", "(ii)", "()", "maas", "a(sa{sv})", "v"] {
            assert!(is_one_type(sig), "{sig}");
        }
        for sig in ["", "ss", "here", "a", "(i", "a{s}", "a{svs}", "z", "you"] {
            assert!(!is_one_type(sig), "{sig}");
        }
    }
}

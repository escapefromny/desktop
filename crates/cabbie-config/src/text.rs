//! What a `text` action can type: characters on the US keyboard layout.

use crate::keys::Key;

/// One keystroke that types a character on the US layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keystroke {
    pub key: Key,
    pub shift: bool,
}

/// Printable ASCII punctuation, in pairs of (unshifted, shifted), with the
/// key that types them.
const PUNCTUATION: [(char, char, &str); 11] = [
    ('`', '~', "GRAVE"),
    ('-', '_', "MINUS"),
    ('=', '+', "EQUAL"),
    ('[', '{', "LEFTBRACE"),
    (']', '}', "RIGHTBRACE"),
    ('\\', '|', "BACKSLASH"),
    (';', ':', "SEMICOLON"),
    ('\'', '"', "APOSTROPHE"),
    (',', '<', "COMMA"),
    ('.', '>', "DOT"),
    ('/', '?', "SLASH"),
];

/// The shifted symbols on the digit row, for `1` through `0`.
const DIGIT_SHIFTED: [char; 10] = ['!', '@', '#', '$', '%', '^', '&', '*', '(', ')'];

/// The keystroke that types `c` on the US layout: printable ASCII, space,
/// `\n` (Enter) and `\t` (Tab). Anything else needs a `unicode` action.
pub fn us_keystroke(c: char) -> Option<Keystroke> {
    let key = |name: &str| Key::from_name(name).expect("US layout keys are in the table");
    let plain = |name: &str| {
        Some(Keystroke {
            key: key(name),
            shift: false,
        })
    };
    let shifted = |name: &str| {
        Some(Keystroke {
            key: key(name),
            shift: true,
        })
    };
    match c {
        'a'..='z' => plain(&c.to_ascii_uppercase().to_string()),
        'A'..='Z' => shifted(&c.to_string()),
        '0'..='9' => plain(&c.to_string()),
        ' ' => plain("SPACE"),
        '\n' => plain("ENTER"),
        '\t' => plain("TAB"),
        _ => {
            if let Some(i) = DIGIT_SHIFTED.iter().position(|&s| s == c) {
                let digit = if i == 9 {
                    '0'
                } else {
                    char::from(b'1' + i as u8)
                };
                return shifted(&digit.to_string());
            }
            let &(base, _, name) = PUNCTUATION.iter().find(|&&(a, b, _)| a == c || b == c)?;
            if base == c {
                plain(name)
            } else {
                shifted(name)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(c: char) -> (&'static str, bool) {
        let k = us_keystroke(c).unwrap_or_else(|| panic!("{c:?}"));
        (k.key.name(), k.shift)
    }

    #[test]
    fn letters_and_digits() {
        assert_eq!(stroke('a'), ("A", false));
        assert_eq!(stroke('Z'), ("Z", true));
        assert_eq!(stroke('0'), ("0", false));
        assert_eq!(stroke('7'), ("7", false));
    }

    #[test]
    fn shifted_digit_row() {
        let row = "!@#$%^&*()";
        let digits = "1234567890";
        for (s, d) in row.chars().zip(digits.chars()) {
            assert_eq!(stroke(s), (d.to_string().leak() as &str, true), "{s}");
        }
    }

    #[test]
    fn punctuation_and_whitespace() {
        assert_eq!(stroke(':'), ("SEMICOLON", true));
        assert_eq!(stroke('/'), ("SLASH", false));
        assert_eq!(stroke('?'), ("SLASH", true));
        assert_eq!(stroke('"'), ("APOSTROPHE", true));
        assert_eq!(stroke('~'), ("GRAVE", true));
        assert_eq!(stroke(' '), ("SPACE", false));
        assert_eq!(stroke('\n'), ("ENTER", false));
        assert_eq!(stroke('\t'), ("TAB", false));
    }

    #[test]
    fn all_printable_ascii_is_typeable() {
        for b in 0x20u8..0x7f {
            assert!(us_keystroke(char::from(b)).is_some(), "{:?}", char::from(b));
        }
    }

    #[test]
    fn everything_else_is_not() {
        for c in ['é', '€', '\r', '\0', '\u{7f}', 'ß', '😀', '\u{a0}'] {
            assert_eq!(us_keystroke(c), None, "{c:?}");
        }
    }
}

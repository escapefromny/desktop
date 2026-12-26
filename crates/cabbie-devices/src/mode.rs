//! cabbie's own output device names, and test mode.
//!
//! In normal mode cabbie's outputs are [`OUTPUT_KEYBOARD`] and
//! [`OUTPUT_POINTER`]; the libinput quirk the install ships matches the
//! keyboard's name exactly. In test mode (keys.md, Test plan) every name
//! cabbie creates or touches starts with a [`TestPrefix`], which itself
//! starts with `cabbie-test`, so the desktop ignores the outputs and cabbie
//! refuses to open any device a test did not create.

use std::fmt;

use crate::linux::device_test::DEVICE_NAME_PREFIX;

/// The uinput name of cabbie's output keyboard.
pub const OUTPUT_KEYBOARD: &str = "cabbie keyboard";

/// The uinput name of cabbie's output pointer, which carries the pointer
/// events of grabbed combo receivers.
pub const OUTPUT_POINTER: &str = "cabbie pointer";

/// The longest test prefix: uinput names hold 79 bytes, and the outputs
/// append ` output keyboard`.
pub const MAX_TEST_PREFIX: usize = 48;

/// A validated test-mode name prefix: it starts with `cabbie-test`, is at
/// most [`MAX_TEST_PREFIX`] bytes, and holds only printable ASCII.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TestPrefix(String);

/// Why a test prefix was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BadPrefix(pub String);

impl fmt::Display for BadPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "test prefix {:?} must start with {DEVICE_NAME_PREFIX:?}, be printable ASCII and at most {MAX_TEST_PREFIX} bytes",
            self.0
        )
    }
}

impl std::error::Error for BadPrefix {}

impl TestPrefix {
    pub fn new(prefix: &str) -> Result<TestPrefix, BadPrefix> {
        let ok = prefix.starts_with(DEVICE_NAME_PREFIX)
            && prefix.len() <= MAX_TEST_PREFIX
            && prefix.bytes().all(|b| (b' '..=b'~').contains(&b));
        if ok {
            Ok(TestPrefix(prefix.to_owned()))
        } else {
            Err(BadPrefix(prefix.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether cabbie runs for real or under a device test.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Normal,
    /// Only devices whose names start with the prefix are opened.
    Test(TestPrefix),
}

impl Mode {
    /// The name cabbie gives its output keyboard.
    pub fn output_keyboard(&self) -> String {
        match self {
            Mode::Normal => OUTPUT_KEYBOARD.to_owned(),
            Mode::Test(p) => format!("{} output keyboard", p.0),
        }
    }

    /// The name cabbie gives its output pointer.
    pub fn output_pointer(&self) -> String {
        match self {
            Mode::Normal => OUTPUT_POINTER.to_owned(),
            Mode::Test(p) => format!("{} output pointer", p.0),
        }
    }

    /// Reports whether `name` is one of cabbie's outputs, in this mode or
    /// in normal mode.
    pub fn is_own_output(&self, name: &str) -> bool {
        name == OUTPUT_KEYBOARD
            || name == OUTPUT_POINTER
            || name == self.output_keyboard()
            || name == self.output_pointer()
    }

    /// Reports whether this mode lets cabbie open a device named `name`:
    /// always in normal mode; in test mode only when the name is the prefix
    /// or the prefix followed by a space, so `cabbie-test-a1` never opens
    /// another test's `cabbie-test-a10 kbd`.
    pub fn may_open(&self, name: &str) -> bool {
        match self {
            Mode::Normal => true,
            Mode::Test(p) => name
                .strip_prefix(p.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_names_match_the_install_assets() {
        assert_eq!(OUTPUT_KEYBOARD, "cabbie keyboard");
        assert_eq!(OUTPUT_POINTER, "cabbie pointer");
        assert_eq!(Mode::Normal.output_keyboard(), OUTPUT_KEYBOARD);
        assert_eq!(Mode::Normal.output_pointer(), OUTPUT_POINTER);
    }

    #[test]
    fn test_outputs_carry_the_prefix() {
        let m = Mode::Test(TestPrefix::new("cabbie-test-a1").unwrap());
        assert_eq!(m.output_keyboard(), "cabbie-test-a1 output keyboard");
        assert_eq!(m.output_pointer(), "cabbie-test-a1 output pointer");
        assert!(m.output_keyboard().starts_with(DEVICE_NAME_PREFIX));
    }

    #[test]
    fn prefixes_must_start_with_cabbie_test() {
        for ok in [
            "cabbie-test",
            "cabbie-test-x",
            &format!("cabbie-test{}", "x".repeat(37)),
        ] {
            assert_eq!(TestPrefix::new(ok).unwrap().as_str(), ok);
        }
        for bad in [
            "",
            "cabbie",
            "cabbie keyboard",
            "Cabbie-test",
            " cabbie-test",
            "xcabbie-test",
            "cabbie-test\n",
            "cabbie-test-é",
            &format!("cabbie-test{}", "x".repeat(38)),
        ] {
            assert_eq!(
                TestPrefix::new(bad),
                Err(BadPrefix(bad.to_owned())),
                "{bad:?}"
            );
        }
        assert!(
            BadPrefix("x".into())
                .to_string()
                .contains("\"cabbie-test\"")
        );
    }

    #[test]
    fn longest_output_name_fits_uinput() {
        let p = TestPrefix::new(&format!("cabbie-test{}", "x".repeat(37))).unwrap();
        let m = Mode::Test(p);
        assert!(m.output_keyboard().len() < 80 && m.output_pointer().len() < 80);
    }

    #[test]
    fn own_outputs_in_either_mode() {
        let t = Mode::Test(TestPrefix::new("cabbie-test-a1").unwrap());
        for m in [&Mode::Normal, &t] {
            assert!(m.is_own_output("cabbie keyboard"));
            assert!(m.is_own_output("cabbie pointer"));
            assert!(!m.is_own_output("cabbie keyboard 2"));
            assert!(!m.is_own_output("Cabbie Keyboard"));
        }
        assert!(t.is_own_output("cabbie-test-a1 output keyboard"));
        assert!(t.is_own_output("cabbie-test-a1 output pointer"));
        assert!(!t.is_own_output("cabbie-test-a1 kbd"));
        assert!(!Mode::Normal.is_own_output("cabbie-test-a1 output keyboard"));
    }

    #[test]
    fn test_mode_opens_only_prefixed_devices() {
        let t = Mode::Test(TestPrefix::new("cabbie-test-a1").unwrap());
        assert!(t.may_open("cabbie-test-a1 kbd"));
        assert!(t.may_open("cabbie-test-a1"));
        for name in [
            "cabbie-test-a2 kbd",
            "cabbie-test-a10 kbd",
            "cabbie-test-a1-kbd",
            "cabbie-test",
            "AT Translated Set 2 keyboard",
            "",
            "cabbie keyboard",
        ] {
            assert!(!t.may_open(name), "{name:?}");
        }
        assert!(Mode::Normal.may_open("AT Translated Set 2 keyboard"));
    }
}

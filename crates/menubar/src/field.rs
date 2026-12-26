//! A password to type, in a menu's row. Places are from the row's own top
//! left corner.
use crate::geometry::{rect, Rect, Spot};

/// More than any Wi-Fi password.
const LONGEST: usize = 128;
/// At the row's right end: showing what is typed, and Join.
const EYE: f32 = 26.0;
const JOIN: f32 = 44.0;

/// Something that must never be in a log.
#[derive(Clone, Default, PartialEq)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// The network it is for.
    pub ssid: Vec<u8>,
    pub text: Secret,
    /// Shown as typed, not as dots.
    pub plain: bool,
    /// Shorter cannot be right.
    least: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Nothing,
    Eye,
    Join,
}

pub fn eye(row: Rect) -> Rect {
    rect(row.w - JOIN - EYE, 0.0, EYE, row.h)
}

pub fn join(row: Rect) -> Rect {
    rect(row.w - JOIN, 0.0, JOIN, row.h)
}

impl Field {
    pub fn new(ssid: Vec<u8>, least: usize) -> Field {
        Field { ssid, text: Secret::default(), plain: false, least }
    }

    pub fn insert(&mut self, typed: &str) {
        // A pasted password often brings a line's end along.
        self.text.0.extend(typed.chars().filter(|c| !c.is_control()));
        if let Some((end, _)) = self.text.0.char_indices().nth(LONGEST) {
            self.text.0.truncate(end);
        }
    }

    pub fn delete(&mut self) {
        self.text.0.pop();
    }

    pub fn ready(&self) -> bool {
        self.text.0.chars().count() >= self.least
    }

    pub fn hit(&self, row: Rect, p: Spot) -> Hit {
        if eye(row).contains(p) {
            Hit::Eye
        } else if join(row).contains(p) {
            Hit::Join
        } else {
            Hit::Nothing
        }
    }

    /// The end of what is typed, `most` letters of it, where typing goes on.
    pub fn shown(&self, most: usize) -> String {
        let count = self.text.0.chars().count();
        if self.plain {
            self.text.0.chars().skip(count.saturating_sub(most)).collect()
        } else {
            "•".repeat(count.min(most))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::spot;

    #[test]
    fn takes_what_is_typed_and_pasted() {
        let mut f = Field::new(b"net".to_vec(), 8);
        f.insert("päss");
        assert!(!f.ready());
        f.insert("wörd\r\n\t");
        assert_eq!((f.text.0.as_str(), f.ready()), ("pässwörd", true));
        f.delete();
        assert_eq!((f.text.0.as_str(), f.ready()), ("pässwör", false));
        f.insert(&"é".repeat(500));
        assert_eq!(f.text.0.chars().count(), LONGEST);
        let mut empty = Field::new(vec![], 0);
        empty.delete();
        assert!(empty.ready());
    }

    #[test]
    fn dots_until_asked_and_only_the_end() {
        let mut f = Field::new(vec![], 0);
        f.insert("abcdef");
        assert_eq!((f.shown(10), f.shown(3)), ("••••••".into(), "•••".into()));
        f.plain = true;
        assert_eq!((f.shown(10), f.shown(3)), ("abcdef".into(), "def".into()));
    }

    #[test]
    fn never_prints_itself() {
        let mut f = Field::new(vec![], 0);
        f.insert("hunter2");
        assert!(!format!("{f:?}").contains("hunter2"));
    }

    #[test]
    fn has_two_buttons_at_its_end() {
        let (f, row) = (Field::new(vec![], 0), rect(100.0, 200.0, 260.0, 34.0));
        assert_eq!(f.hit(row, spot(250.0, 10.0)), Hit::Join);
        assert_eq!(f.hit(row, spot(200.0, 10.0)), Hit::Eye);
        assert_eq!(f.hit(row, spot(50.0, 10.0)), Hit::Nothing);
    }
}

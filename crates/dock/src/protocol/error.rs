//! Why a line was rejected. The class names are the protocol's, shared with
//! the TypeScript end and the fixtures.
use std::fmt;

/// What was wrong with a line, checked in this order: the first that applies
/// is the one reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reject {
    /// Longer than [`super::MAX_LINE_BYTES`].
    TooLong,
    /// Not valid UTF-8.
    NotUtf8,
    /// Nested deeper than [`super::MAX_DEPTH`].
    TooDeep,
    /// Not JSON, or JSON this protocol cannot carry (a lone surrogate, a
    /// number out of the double range).
    BadJson,
    /// JSON, but not an object.
    NotObject,
    /// No `type`, or a `type` that is not a string.
    NoType,
    /// A `type` this direction does not have.
    UnknownType,
    /// A known message with a field missing, of the wrong type or out of
    /// range.
    BadField,
}

impl Reject {
    /// Every class, in the order they are checked.
    pub const ALL: [Reject; 8] = [
        Reject::TooLong,
        Reject::NotUtf8,
        Reject::TooDeep,
        Reject::BadJson,
        Reject::NotObject,
        Reject::NoType,
        Reject::UnknownType,
        Reject::BadField,
    ];

    /// The protocol's name for it, as in `PROTOCOL.md` and the fixtures.
    pub fn name(self) -> &'static str {
        match self {
            Reject::TooLong => "too-long",
            Reject::NotUtf8 => "not-utf8",
            Reject::TooDeep => "too-deep",
            Reject::BadJson => "bad-json",
            Reject::NotObject => "not-object",
            Reject::NoType => "no-type",
            Reject::UnknownType => "unknown-type",
            Reject::BadField => "bad-field",
        }
    }

    pub fn from_name(name: &str) -> Option<Reject> {
        Reject::ALL.into_iter().find(|r| r.name() == name)
    }
}

/// A rejected line: its class, the field's path for a bad field
/// (`tiles[2].state`), and what was expected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError {
    pub reject: Reject,
    pub at: Option<String>,
    pub detail: String,
}

impl DecodeError {
    pub(crate) fn new(reject: Reject, detail: impl Into<String>) -> DecodeError {
        DecodeError {
            reject,
            at: None,
            detail: detail.into(),
        }
    }

    pub(crate) fn field(at: impl Into<String>, detail: impl Into<String>) -> DecodeError {
        DecodeError {
            reject: Reject::BadField,
            at: Some(at.into()),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.at {
            Some(at) => write!(f, "{} at {at}: {}", self.reject.name(), self.detail),
            None => write!(f, "{}: {}", self.reject.name(), self.detail),
        }
    }
}

impl std::error::Error for DecodeError {}

/// A message that would not decode on the other end (a number that is not
/// finite, a value out of range, a line too long), so it was not encoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodeError(pub DecodeError);

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not encoded, the line would be rejected: {}", self.0)
    }
}

impl std::error::Error for EncodeError {}

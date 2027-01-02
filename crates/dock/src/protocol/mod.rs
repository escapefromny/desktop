//! The dock's protocol with its host in GNOME Shell: one JSON object a line,
//! the host's on the program's stdin, the program's on its stdout.
//! `PROTOCOL.md` beside this crate is the description; this module is its
//! Rust end and `extension/src/dock/protocol*.ts` the other.
//! `protocol-fixtures.jsonl` holds lines both ends' tests decode, re-encode
//! and reject alike.
//!
//! Decoding never panics: every input is a message or a [`DecodeError`]
//! naming the [`Reject`] class (shared with the TypeScript end) and, for a
//! bad field, its path. Encoding checks its own output with the decoder, so
//! nothing is ever written that the other end would reject.

mod error;
mod fields;
mod hello;
mod host;
mod line;
mod menu;
mod page;
mod program;
mod state;
mod tiles;

#[cfg(test)]
mod tests;

pub use error::{DecodeError, EncodeError, Reject};
pub use hello::{Hello, first_line_from_host};
pub use host::{HostMessage, decode_host};
pub use line::{LineReader, Next, depth};
pub use menu::MenuEntry;
pub use page::{Display, Does, Item, Page, PageKind, View};
pub use program::{ProgramMessage, decode_program};
pub use state::{Config, Screen};
pub use tiles::{AppState, Drag, Face, Layer, Tile};

/// The protocol's version, sent in both `hello`s. Both ends must speak the
/// same one; `protocol-fixtures.jsonl` and the TypeScript end carry it too.
pub const VERSION: u32 = 5;

/// The longest line either end accepts or writes, in bytes, without its
/// `\n`.
pub const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;

/// The deepest nesting of arrays and objects a line may have (the message
/// itself is 1).
pub const MAX_DEPTH: usize = 16;

/// The program's exit status when the host's first line is not a `hello` of
/// this [`VERSION`].
pub const EXIT_PROTOCOL: i32 = 3;

/// Decoded host messages the program holds before its reader stops reading
/// stdin, so a stalled UI makes the host coalesce instead of the program
/// growing.
pub const INBOX_LEN: usize = 16;

/// Messages the program holds for stdout while the host is not reading;
/// more are dropped (and counted), never waited for on the UI thread.
pub const OUTBOX_LEN: usize = 64;

/// The smallest resting icon size (as the extension's `clampIconSize`).
pub const ICON_SIZE_MIN: u32 = 16;

/// The largest resting icon size.
pub const ICON_SIZE_MAX: u32 = 128;

/// The smallest magnified icon size; 0 is no magnification (as the
/// extension's `clampMagnification`).
pub const MAGNIFICATION_MIN: u32 = 16;

/// The largest magnified icon size.
pub const MAGNIFICATION_MAX: u32 = 128;

/// The dock's background and the grid's are solid (as the extension's `clampOpacity`).
pub const OPACITY_MAX: u32 = 100;

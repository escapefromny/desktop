//! The handshake, as the program sees it. `hello` is the one message whose
//! shape never changes, so two ends of different versions still understand
//! that much of each other.
use super::VERSION;
use super::host::{HostMessage, decode_host};

/// What the host's first line says about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hello {
    /// A `hello` of this [`VERSION`]: carry on.
    Matches,
    /// A `hello` of another version: exit with [`super::EXIT_PROTOCOL`].
    Mismatch { version: u32 },
    /// Anything else: exit with [`super::EXIT_PROTOCOL`]. Says what it was.
    NotHello(String),
}

/// Checks the host's first line.
pub fn first_line_from_host(line: &[u8]) -> Hello {
    match decode_host(line) {
        Ok(HostMessage::Hello { version }) if version == VERSION => Hello::Matches,
        Ok(HostMessage::Hello { version }) => Hello::Mismatch { version },
        Ok(other) => Hello::NotHello(format!("the first message was {}, not hello", other.name())),
        Err(e) => Hello::NotHello(format!("the first line was rejected: {e}")),
    }
}

//! The program's end of the pipes to its host (`PROTOCOL.md`, "Queues and
//! back-pressure"): the handshake, a reader thread that decodes stdin and
//! makes the pictures, a page thread for the slow stacks, and a writer
//! thread for stdout. The UI thread only ever takes from the inbox and puts
//! into the outbox, and neither blocks it.

mod handshake;
mod outbox;
mod pages;
mod reader;
mod rejections;

#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use handshake::{Start, handshake, write_hello};
pub use outbox::Outbox;
pub use reader::spawn;
pub use rejections::Rejections;

use crate::art::page::Page;
use crate::model::tile::Tile;
use crate::protocol::HostMessage;

/// What the UI thread hears, in the order the host said it (but pages,
/// which arrive when they are made).
#[derive(Debug)]
pub enum Event {
    /// Any message but `tiles`, `stack` and `subfolder`.
    Host(HostMessage),
    /// `tiles`, with their pictures.
    Tiles(Vec<Tile>),
    /// `stack`, with its pictures.
    Stack(Arc<Page>),
    /// `subfolder`, with its pictures (always for a grid).
    Subfolder(Arc<Page>),
    /// stdin ended: the host is gone.
    End,
    /// stdin could not be read (logged): the program ends as a failure.
    Failed,
}

/// The inbox: bounded, so a stalled UI stops the reader, the pipe fills and
/// the host's queue coalesces.
pub fn inbox() -> (async_channel::Sender<Event>, async_channel::Receiver<Event>) {
    async_channel::bounded(crate::protocol::INBOX_LEN)
}

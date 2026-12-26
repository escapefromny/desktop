//! The reader thread: stdin's lines decoded, rejected lines dropped and
//! logged, tiles given their pictures, pages handed to the page thread, and
//! everything else passed to the UI in order through the bounded inbox.
use std::io::{self, BufRead};
use std::sync::mpsc;
use std::thread::JoinHandle;

use async_channel::Sender;

use super::pages::{self, Job};
use super::{Event, Rejections};
use crate::log;
use crate::model::screen::sane_scale;
use crate::model::tile::{self, Pictures};
use crate::protocol::{self, HostMessage, LineReader, Next, Reject, decode_host};

/// Pages waiting for the page thread; when it is behind, the reader waits
/// too, and so the host's queue coalesces.
const PAGE_QUEUE: usize = 8;

struct Reader {
    inbox: Sender<Event>,
    pages: mpsc::SyncSender<Job>,
    rejections: Rejections,
    pictures: Pictures,
    scale: f64,
    /// The last tiles, to draw again at a new scale.
    tiles: Vec<protocol::Tile>,
}

impl Reader {
    fn send(&self, event: Event) -> bool {
        self.inbox.send_blocking(event).is_ok()
    }

    fn tiles(&mut self) -> bool {
        let made = tile::prepare(&self.tiles, self.scale, &mut self.pictures);
        log::step(log::Step::Pictures);
        self.send(Event::Tiles(made))
    }

    /// Passes one message on; false when the UI is gone.
    fn route(&mut self, message: HostMessage) -> bool {
        match message {
            HostMessage::Hello { .. } => {
                Rejections::log(self.rejections.untimely("hello"));
                true
            }
            HostMessage::Tiles(tiles) => {
                let keys = tiles.iter().map(|t| t.key().to_string()).collect();
                self.tiles = tiles;
                self.pages.send(Job::Keep(keys)).is_ok() && self.tiles()
            }
            HostMessage::Stack {
                view,
                display,
                page,
            } => self
                .pages
                .send(Job::Stack {
                    view,
                    display,
                    page,
                })
                .is_ok(),
            HostMessage::Subfolder(page) => self.pages.send(Job::Subfolder(page)).is_ok(),
            HostMessage::Screen(screen) => {
                let scale = sane_scale(screen.scale);
                let changed = scale != self.scale;
                self.scale = scale;
                let sent = self.send(Event::Host(HostMessage::Screen(screen)));
                if !changed {
                    return sent;
                }
                sent && self.pages.send(Job::Scale(scale)).is_ok()
                    && (self.tiles.is_empty() || self.tiles())
            }
            other => self.send(Event::Host(other)),
        }
    }

    fn reject(&mut self, e: &protocol::DecodeError, line: &[u8]) {
        Rejections::log(self.rejections.reject(e, line));
    }
}

/// Reads the host after its `hello` until stdin ends, then sends
/// [`Event::End`], or until it cannot be read, then [`Event::Failed`]. The
/// page thread runs beside it.
pub fn spawn<R: BufRead + Send + 'static>(
    mut lines: LineReader<R>,
    inbox: Sender<Event>,
) -> io::Result<JoinHandle<()>> {
    let (pages_tx, pages_rx) = mpsc::sync_channel(PAGE_QUEUE);
    let page_inbox = inbox.clone();
    std::thread::Builder::new()
        .name("efny-dock pages".into())
        .spawn(move || pages::run(pages_rx, page_inbox))?;
    let mut reader = Reader {
        inbox,
        pages: pages_tx,
        rejections: Rejections::default(),
        pictures: Pictures::default(),
        scale: 1.0,
        tiles: Vec::new(),
    };
    std::thread::Builder::new()
        .name("efny-dock stdin".into())
        .spawn(move || {
            let last = loop {
                let going = match lines.next_line() {
                    Ok(Next::Line(line)) => match decode_host(line) {
                        Ok(message) => reader.route(message),
                        Err(e) => {
                            reader.reject(&e, line);
                            true
                        }
                    },
                    Ok(Next::TooLong) => {
                        let detail = format!("more than {} bytes", protocol::MAX_LINE_BYTES);
                        let e = protocol::DecodeError::new(Reject::TooLong, detail);
                        reader.reject(&e, b"");
                        true
                    }
                    Ok(Next::End) => break Event::End,
                    Err(e) => {
                        log::line(format_args!("could not read stdin: {e}"));
                        break Event::Failed;
                    }
                };
                if !going {
                    return;
                }
            };
            let _ = reader.send(last);
        })
}

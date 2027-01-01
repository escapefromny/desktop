//! An open stack's state: which body it shows, how far it has opened or
//! closed, what the pointer and the keys do, and what it says to the host.
//! Time is the caller's (milliseconds), so it is testable without frames.
use std::path::PathBuf;
use std::sync::Arc;

use super::Target;
use super::fan::FanBody;
use super::glass::Glass;
use super::grid::GridBody;
use crate::art::Picture;
use crate::art::page::Page;
use crate::geometry::{fan, grid};
use crate::log;
use crate::protocol::{Does, ProgramMessage, Screen};

#[derive(Debug)]
pub enum Body {
    Fan(FanBody),
    Grid(GridBody),
}

/// What the UI is to do for the view.
#[derive(Debug)]
pub enum Act {
    Say(ProgramMessage),
    /// The close has begun: take no more clicks.
    Closing,
    /// Build a grid for `page` off the UI thread and [`View::show`] it
    /// with this `ticket`.
    Build {
        ticket: u64,
        page: Arc<Page>,
        back: bool,
    },
    /// Hand a file or folder drag to the platform.
    Drag(Dragged),
}

/// The file or folder a drag carries out of a stack.
#[derive(Clone, Debug)]
pub struct Dragged {
    pub path: PathBuf,
    pub directory: bool,
    /// What goes along under the pointer, and the side it is drawn at: as
    /// it looked in the view, upright.
    pub icon: Option<(Picture, f64)>,
}

impl PartialEq for Dragged {
    fn eq(&self, other: &Dragged) -> bool {
        let Dragged {
            path,
            directory,
            icon,
        } = self;
        let same = match (icon, &other.icon) {
            (Some((a, m)), Some((b, n))) => Arc::ptr_eq(a, b) && m == n,
            (None, None) => true,
            _ => false,
        };
        same && *path == other.path && *directory == other.directory
    }
}

impl PartialEq for Act {
    fn eq(&self, other: &Act) -> bool {
        match (self, other) {
            (Act::Say(a), Act::Say(b)) => a == b,
            (Act::Closing, Act::Closing) => true,
            (
                Act::Build {
                    ticket: t,
                    page: p,
                    back: b,
                },
                Act::Build {
                    ticket: u,
                    page: q,
                    back: c,
                },
            ) => t == u && Arc::ptr_eq(p, q) && b == c,
            (Act::Drag(a), Act::Drag(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Debug)]
pub struct View {
    page: Arc<Page>,
    /// The folders above the one shown (the grid only).
    above: Vec<Arc<Page>>,
    pub screen: Screen,
    pub tile: (f64, f64),
    /// The dock's strip: the view takes no clicks there.
    pub strip: [f64; 4],
    body: Body,
    /// The first frame waits for the pictures, so time starts after it.
    started: Option<f64>,
    /// When the close began, and the progress (and the grid's opacity) then.
    closing: Option<(f64, (f64, f64))>,
    pub hot: Option<Target>,
    pressed: Option<(Target, (f64, f64))>,
    /// The last body asked for: one built for an older ask is dropped.
    ticket: u64,
    building: bool,
}

impl Body {
    /// See [`GridBody::inked`]. The fan's words are coloured as it is drawn.
    pub fn inked(self, glass: &Glass) -> Body {
        match self {
            Body::Grid(g) => Body::Grid(g.inked(glass)),
            fan => fan,
        }
    }
}

/// The body `page` opens with. Slow: off the UI thread.
pub fn first_body(page: &Page, tile: (f64, f64), screen: &Screen) -> Body {
    if page.fan {
        Body::Fan(FanBody::build(page, tile, screen))
    } else {
        Body::Grid(GridBody::build(page, false, tile, screen))
    }
}

pub mod input;

impl View {
    pub fn new(
        page: Arc<Page>,
        body: Body,
        screen: Screen,
        tile: (f64, f64),
        strip: [f64; 4],
    ) -> View {
        View {
            page,
            above: vec![],
            screen,
            tile,
            strip,
            body,
            started: None,
            closing: None,
            hot: None,
            pressed: None,
            ticket: 0,
            building: false,
        }
    }

    pub fn body(&self) -> &Body {
        &self.body
    }

    pub fn page(&self) -> &Page {
        &self.page
    }

    pub fn closing(&self) -> bool {
        self.closing.is_some()
    }

    pub fn started(&self) -> bool {
        self.started.is_some()
    }

    /// The first frame is on screen: the motion starts.
    pub fn start(&mut self, now: f64) {
        self.started.get_or_insert(now);
    }

    fn since(&self, now: f64) -> f64 {
        self.started.map_or(0.0, |t| (now - t).max(0.0))
    }

    /// The fan's progress, or the grid's scale; and the grid's opacity.
    pub fn progress(&self, now: f64) -> (f64, f64) {
        match (&self.body, self.closing) {
            (Body::Fan(_), None) => (fan::opening(self.since(now)).0, 1.0),
            (Body::Fan(_), Some((at, from))) => {
                (fan::closing(now - at, from.0, self.page.pile).0, 1.0)
            }
            (Body::Grid(_), None) => grid::opening(self.since(now)),
            (Body::Grid(_), Some((at, from))) => grid::closing(now - at, from),
        }
    }

    /// The fan's row look at `now`.
    pub fn look(&self, now: f64) -> fan::Look {
        match self.closing {
            Some((at, from)) => fan::closing(now - at, from.0, self.page.pile).1,
            None => fan::opening(self.since(now)).1,
        }
    }

    /// Whether the open or the close is over.
    pub fn done(&self, now: f64) -> bool {
        match (&self.body, self.closing, self.started) {
            (Body::Fan(_), Some((at, _)), _) => now - at >= fan::close_ms(self.page.pile),
            (Body::Grid(_), Some((at, _)), _) => now - at >= grid::CLOSE_MS,
            (Body::Fan(_), None, Some(at)) => fan::open_done(now - at),
            (Body::Grid(_), None, Some(at)) => grid::open_done(now - at),
            (_, None, None) => false,
        }
    }

    /// Begins the close, from wherever the open is.
    pub fn close(&mut self, now: f64) -> Vec<Act> {
        if self.closing.is_some() {
            return vec![];
        }
        self.closing = Some((now, self.progress(now)));
        self.hot = None;
        self.pressed = None;
        vec![Act::Closing]
    }

    fn ask(&mut self, page: Arc<Page>, back: bool) -> Act {
        self.ticket += 1;
        self.building = true;
        self.page = page.clone();
        self.hot = None;
        self.pressed = None;
        Act::Build {
            ticket: self.ticket,
            page,
            back,
        }
    }

    /// A grid built for `ticket`; dropped if another was asked for since.
    pub fn show(&mut self, ticket: u64, body: GridBody) {
        if ticket == self.ticket {
            self.body = Body::Grid(body);
            self.building = false;
            self.hot = None;
        }
    }

    /// A folder inside the grid has been read (`subfolder`): shown if the
    /// grid still shows that folder.
    pub fn arrived(&mut self, page: Arc<Page>) -> Vec<Act> {
        let same = page.key == self.page.key && page.uri == self.page.uri;
        if self.above.is_empty() || !same || self.closing() {
            return vec![];
        }
        vec![self.ask(page, true)]
    }
}

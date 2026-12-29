//! What the pointer and the keys do to an open view.
use std::path::PathBuf;

use super::*;

/// How far a left press on a file or folder must move (logical px) before it
/// becomes an outbound drag instead of a click.
pub const DRAG_DISTANCE: f64 = 6.0;

/// The local path of a `file://` URI, percent-decoded; `None` for any other
/// scheme, a non-local host, a relative path, a bad `%` escape, a NUL byte,
/// or non-UTF-8 bytes.
pub fn uri_path(uri: &str) -> Option<PathBuf> {
    let rest = uri
        .strip_prefix("file://localhost/")
        .or_else(|| uri.strip_prefix("file:///"))?;
    let mut out = Vec::with_capacity(rest.len() + 1);
    out.push(b'/');
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = if bytes[i] == b'%' {
            let hi = char::from(*bytes.get(i + 1)?).to_digit(16)?;
            let lo = char::from(*bytes.get(i + 2)?).to_digit(16)?;
            i += 3;
            ((hi << 4) | lo) as u8
        } else {
            i += 1;
            bytes[i - 1]
        };
        if b == 0 {
            return None;
        }
        out.push(b);
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?))
}

impl View {
    fn shown_items(&self) -> usize {
        match &self.body {
            Body::Fan(f) => f.items(),
            Body::Grid(_) => self.page.items.len(),
        }
    }

    fn draggable(&self, target: Target) -> Option<Dragged> {
        if self.building || self.closing() || self.page.apps {
            return None;
        }
        let Target::Item(i) = target else {
            return None;
        };
        let item = self.page.items.get(i).filter(|_| i < self.shown_items())?;
        let directory = match item.does {
            Does::Open => false,
            Does::Folder => true,
            Does::Nothing => return None,
        };
        let side = match &self.body {
            Body::Fan(_) => fan::ICON,
            Body::Grid(_) => grid::ICON,
        };
        Some(Dragged {
            path: uri_path(&item.id)?,
            directory,
            icon: item.icon.as_ref().map(|i| (i.image.clone(), side)),
        })
    }

    pub fn activate(&mut self, target: Target, now: f64) -> Vec<Act> {
        if self.building || self.closing() {
            return vec![];
        }
        let in_grid = matches!(self.body, Body::Grid(_));
        let Target::Item(i) = target else {
            return match self.above.pop() {
                Some(page) => {
                    let back = !self.above.is_empty();
                    vec![self.ask(page, back)]
                }
                None => vec![],
            };
        };
        let shown = self.shown_items();
        let key = self.page.key.clone();
        let mut acts = vec![];
        match self.page.items.get(i).filter(|_| i < shown) {
            Some(item) => match item.does {
                Does::Folder if in_grid => {
                    let (uri, title) = (item.id.clone(), item.name.clone());
                    acts.push(Act::Say(ProgramMessage::EnterFolder {
                        key,
                        uri: uri.clone(),
                        title: title.clone(),
                    }));
                    let next = Arc::new(self.page.loading(&title, &uri));
                    self.above.push(self.page.clone());
                    acts.push(self.ask(next, true));
                    return acts;
                }
                Does::Folder => acts.push(Act::Say(ProgramMessage::ShowFolder {
                    uri: item.id.clone(),
                })),
                Does::Open => acts.push(Act::Say(ProgramMessage::OpenItem {
                    key,
                    id: item.id.clone(),
                })),
                Does::Nothing => log::line(format_args!(
                    "{} is a broken link: nothing to open",
                    log::shown(&item.id)
                )),
            },
            None if self.page.apps => acts.push(Act::Say(ProgramMessage::ShowApps)),
            None => {
                if let Some(uri) = self.page.uri.clone().filter(|u| !u.is_empty()) {
                    acts.push(Act::Say(ProgramMessage::ShowFolder { uri }));
                }
            }
        }
        acts.extend(self.close(now));
        acts
    }

    pub fn hit(&self, p: (f64, f64)) -> Option<Target> {
        match &self.body {
            Body::Fan(f) => f.hit(p).map(Target::Item),
            Body::Grid(g) => g.hit(p),
        }
    }

    /// The pointer moved to `p`; true when what is hot changed.
    pub fn moved(&mut self, p: (f64, f64)) -> bool {
        let hot = if self.closing() { None } else { self.hit(p) };
        std::mem::replace(&mut self.hot, hot) != hot
    }

    /// A press at `p` (`left`: the left button). A press on nothing that
    /// is not the grid's panel closes the view.
    pub fn press(&mut self, p: (f64, f64), left: bool, now: f64) -> Vec<Act> {
        if self.closing() {
            return vec![];
        }
        self.pressed = self.hit(p).filter(|_| left).map(|t| (t, p));
        let inside = matches!(&self.body, Body::Grid(g) if g.contains(p));
        if self.pressed.is_none() && !inside {
            return self.close(now);
        }
        vec![]
    }

    /// The left button came up at `p`: what it went down on, it activates.
    pub fn release(&mut self, p: (f64, f64), now: f64) -> Vec<Act> {
        match self.pressed.take() {
            Some((t, _)) if self.hit(p) == Some(t) => self.activate(t, now),
            _ => vec![],
        }
    }

    pub fn key(&mut self, key: &str, now: f64) -> Vec<Act> {
        match key {
            "escape" => self.close(now),
            "enter" | "space" => match self.hot {
                Some(t) => self.activate(t, now),
                None => vec![],
            },
            "up" | "down" | "left" | "right" if !self.building => {
                let to = match &mut self.body {
                    Body::Fan(f) => f.step(self.hot, key),
                    Body::Grid(g) => g.step(self.hot, key),
                };
                self.hot = to.or(self.hot);
                vec![]
            }
            _ => vec![],
        }
    }

    /// A scroll of `by` pixels at `p` (the grid only).
    pub fn scroll(&mut self, by: f64, p: (f64, f64)) {
        if let Body::Grid(g) = &mut self.body {
            g.scroll(by);
            self.hot = if self.closing.is_some() {
                None
            } else {
                g.hit(p)
            };
        }
    }
    /// A drag move to `p` (`left_down`: the left button is still held).
    /// Promotes a pressed file or folder to an outbound drag once the pointer
    /// moves at least [`DRAG_DISTANCE`] from where it went down, and begins
    /// closing the view.
    pub fn drag(&mut self, p: (f64, f64), left_down: bool, now: f64) -> Vec<Act> {
        if !left_down {
            self.pressed = None;
            return vec![];
        }
        let Some((target, from)) = self.pressed else {
            return vec![];
        };
        if (p.0 - from.0).hypot(p.1 - from.1) < DRAG_DISTANCE {
            return vec![];
        }
        let Some(dragged) = self.draggable(target) else {
            return vec![];
        };
        self.pressed = None;
        let mut acts = vec![Act::Drag(dragged)];
        acts.extend(self.close(now));
        acts
    }
}

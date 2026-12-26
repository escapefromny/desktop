//! What the pointer and the keys do to an open view.
use super::*;

impl View {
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
        let shown = match &self.body {
            Body::Fan(f) => f.items(),
            Body::Grid(_) => self.page.items.len(),
        };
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
        self.pressed = self.hit(p).filter(|_| left);
        let inside = matches!(&self.body, Body::Grid(g) if g.contains(p));
        if self.pressed.is_none() && !inside {
            return self.close(now);
        }
        vec![]
    }

    /// The left button came up at `p`: what it went down on, it activates.
    pub fn release(&mut self, p: (f64, f64), now: f64) -> Vec<Act> {
        match self.pressed.take() {
            Some(t) if self.hit(p) == Some(t) => self.activate(t, now),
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
}

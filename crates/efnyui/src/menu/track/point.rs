//! What the pointer rests on: the highlight, and the flyouts that follow it.
use super::{leads_on, Effect, Track};
use crate::geometry::Spot;
use crate::menu::rows::Acts;

impl<A: Acts> Track<A> {
    /// Highlights what is at `p`, and opens or closes flyouts to match.
    pub(super) fn point(&mut self, p: Spot) -> Effect<A> {
        let Some(o) = &mut self.open else { return Effect::Nothing };
        let Some(c) = o.columns.iter().rposition(|c| c.rect.contains(p)) else {
            // Off the menus: the way to an open flyout stays lit.
            let last = o.columns.last_mut().filter(|_| o.awaited.is_none());
            return if last.is_some_and(|c| c.hot.take().is_some()) { Effect::Redraw } else { Effect::Nothing };
        };
        let hot = o.columns[c].row_at(p).filter(|&i| o.columns[c].rows[i].live());
        let mut changed = false;
        // The rows that lead here.
        for k in 1..=c {
            let parent = o.columns[k].parent;
            changed |= std::mem::replace(&mut o.columns[k - 1].hot, parent) != parent;
        }
        let flown = o.columns.get(c + 1).map(|n| n.parent);
        if flown.is_some_and(|parent| parent != hot) {
            o.columns.truncate(c + 1);
            o.awaited = None;
            changed = true;
        }
        let last = c + 1 == o.columns.len();
        if o.columns[c].hot == hot && !changed && (!last || o.awaited == hot || !leads_on(&o.columns[c], hot)) {
            return Effect::Nothing;
        }
        o.columns[c].hot = hot;
        if !last {
            // Back on the row whose flyout is open: that one has nothing lit.
            if let Some(next) = o.columns.get_mut(c + 1) {
                next.hot = None;
            }
            o.columns.truncate(c + 2);
            return Effect::Redraw;
        }
        if o.awaited.is_some() && o.awaited == hot {
            return Effect::Redraw;
        }
        o.awaited = None;
        match hot {
            Some(i) if leads_on(&o.columns[c], hot) => self.fly(i, false),
            _ => Effect::Redraw,
        }
    }
}

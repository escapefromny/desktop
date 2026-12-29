//! The button: opening and closing, choosing, and taking hold of what a menu
//! has above its rows.
use super::{Effect, Track};
use crate::geometry::Spot;
use crate::menu::head::Head;
use crate::menu::leave::Closed;
use crate::menu::rows::{Acts, Row};

impl<A: Acts> Track<A> {
    pub fn press(&mut self, p: Spot) -> Effect<A> {
        match self.title_at(p) {
            Some(i) if self.title() == Some(i) => self.shut(),
            Some(i) => self.go(i, false, true, p),
            None => self.press_menu(p),
        }
    }

    fn press_menu(&mut self, p: Spot) -> Effect<A> {
        let Some(o) = &mut self.open else { return Effect::Nothing };
        let Some(c) = o.columns.iter().rposition(|c| c.rect.contains(p)) else { return self.shut() };
        let taken = if o.stale { None } else { o.columns[c].head_at(p).and_then(|(head, p)| head.press(p)) };
        if taken.is_some() {
            o.held = Some(c);
        }
        taken.map_or(Effect::Nothing, Into::into)
    }

    pub(super) fn shut(&mut self) -> Effect<A> {
        let Some(o) = self.open.take() else { return Effect::Nothing };
        self.closed = Some(Closed { title: o.title, columns: o.columns, chosen: None });
        Effect::Close
    }

    pub fn release(&mut self, p: Spot) -> Effect<A> {
        let on_title = self.title_at(p).is_some();
        let Some(o) = &mut self.open else { return Effect::Nothing };
        let dragged = std::mem::take(&mut o.pressed);
        if o.held.take().is_some() {
            return Effect::Nothing;
        }
        let over = o.columns.iter().rposition(|c| c.rect.contains(p)).filter(|_| !o.stale);
        if let Some(c) = over {
            return match o.columns[c].row_at(p) {
                Some(i) if matches!(o.columns[c].rows[i], Row::Field(_)) => self.click_field(i, p),
                Some(i) => self.choose(c, i, false),
                None => o.columns[c].head_at(p).map_or(Effect::Nothing, |(head, p)| head.click(p).into()),
            };
        }
        // Dragged off and let go over nothing.
        if dragged && !on_title { self.shut() } else { Effect::Nothing }
    }

    pub(super) fn choose(&mut self, column: usize, i: usize, keyed: bool) -> Effect<A> {
        let Some(o) = &mut self.open else { return Effect::Nothing };
        let last = column + 1 == o.columns.len();
        match &mut o.columns[column].rows[i] {
            Row::Switch { on, act: Some(act), .. } => {
                *on = !*on;
                Effect::Say(act.clone())
            }
            Row::Choice { act, .. } | Row::Network { act, .. } => {
                let act = act.clone();
                match act.asks() {
                    Some(least) => self.ask(i, act, least),
                    None => Effect::Say(act),
                }
            }
            Row::Item { act: Some(act), .. } => {
                let act = act.clone();
                if let Some(mut o) = self.open.take() {
                    o.columns[column].hot = Some(i);
                    self.closed = Some(Closed { title: o.title, columns: o.columns, chosen: Some(column) });
                }
                Effect::Do(act)
            }
            Row::Submenu { .. } if last && o.awaited != Some(i) => self.fly(i, keyed),
            _ => Effect::Nothing,
        }
    }
}

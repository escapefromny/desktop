//! The month under the clock: its days, and where they and its buttons are,
//! from its own top left corner.
use jiff::civil::{Date, Weekday};
use jiff::ToSpan;

use efnyui::geometry::{rect, Rect, Spot};

pub const CELL: (f32, f32) = (36.0, 30.0);
/// The month's name and the buttons, then the weekdays' names.
const NAME: f32 = 34.0;
const WEEKDAYS: f32 = 22.0;
const BUTTON: f32 = 28.0;
/// Below the last week.
const FOOT: f32 = 4.0;
pub const SIZE: (f32, f32) = (CELL.0 * 7.0, NAME + WEEKDAYS + CELL.1 * 6.0 + FOOT);
/// Scrolling this far goes a month.
const ROLL: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Back,
    /// The dot between the arrows, as in macOS Calendar: this month again.
    Today,
    Next,
}

pub const BUTTONS: [Button; 3] = [Button::Back, Button::Today, Button::Next];

impl Button {
    pub fn rect(self) -> Rect {
        let from_right = match self {
            Button::Back => 3.0,
            Button::Today => 2.0,
            Button::Next => 1.0,
        };
        rect(SIZE.0 - from_right * BUTTON, (NAME - BUTTON) / 2.0, BUTTON, BUTTON)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub date: Date,
    /// In the month shown, not the one before or after.
    pub inside: bool,
    pub today: bool,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Month {
    first: Date,
    today: Date,
    week_start: Weekday,
    rolled: f32,
}

impl Month {
    pub fn new(today: Date, week_start: Weekday) -> Month {
        Month { first: today.first_of_month(), today, week_start, rolled: 0.0 }
    }

    pub fn name(&self) -> String {
        self.first.strftime("%B %Y").to_string()
    }

    /// The weekdays' names and places.
    pub fn weekdays(&self) -> Vec<(String, Rect)> {
        self.days().iter().take(7).map(|d| (d.date.strftime("%a").to_string(), rect(d.rect.x, NAME, CELL.0, WEEKDAYS))).collect()
    }

    /// Six weeks, always, so that the menu does not change its height.
    pub fn days(&self) -> Vec<Day> {
        let before = self.first.weekday().since(self.week_start);
        let start = self.first.saturating_sub(i64::from(before).days());
        (0..42u8).map(|i| {
            let date = start.saturating_add(i64::from(i).days());
            let (x, y) = (f32::from(i % 7) * CELL.0, NAME + WEEKDAYS + f32::from(i / 7) * CELL.1);
            Day { date, inside: date.first_of_month() == self.first, today: date == self.today, rect: rect(x, y, CELL.0, CELL.1) }
        }).collect()
    }

    pub fn go(&mut self, months: i64) {
        self.first = self.first.saturating_add(months.months()).first_of_month();
    }

    /// A click at `p`. False if nothing is there.
    pub fn click(&mut self, p: Spot) -> bool {
        match BUTTONS.into_iter().find(|b| b.rect().contains(p)) {
            Some(Button::Back) => self.go(-1),
            Some(Button::Next) => self.go(1),
            Some(Button::Today) => self.first = self.today.first_of_month(),
            None => return false,
        }
        true
    }

    /// Scrolled by `dy`, down being later. True if that changed the month.
    pub fn roll(&mut self, dy: f32) -> bool {
        // Turning back starts over.
        self.rolled = if self.rolled * dy < 0.0 { dy } else { self.rolled + dy };
        if self.rolled.abs() < ROLL {
            return false;
        }
        self.go(if self.rolled > 0.0 { 1 } else { -1 });
        self.rolled = 0.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use efnyui::geometry::spot;
    use jiff::civil::date;

    fn december() -> Month {
        Month::new(date(2026, 12, 22), Weekday::Sunday)
    }

    fn click(m: &mut Month, b: Button) {
        let r = b.rect();
        assert!(m.click(spot(r.x + 5.0, r.y + 5.0)));
    }

    #[test]
    fn six_weeks_from_the_right_day() {
        let days = december().days();
        assert_eq!((days.len(), days[0].date, days[41].date), (42, date(2026, 11, 29), date(2027, 1, 9)));
        assert_eq!(days.iter().filter(|d| d.inside).count(), 31);
        assert_eq!(days.iter().filter(|d| d.today).map(|d| d.date).collect::<Vec<_>>(), [date(2026, 12, 22)]);
        let monday = Month::new(date(2026, 12, 22), Weekday::Monday);
        assert_eq!(monday.days()[0].date, date(2026, 11, 30));
        // February 2026 starts on a Sunday and fills four weeks exactly.
        assert_eq!(Month::new(date(2026, 2, 10), Weekday::Sunday).days()[0].date, date(2026, 2, 1));
    }

    #[test]
    fn names_the_month_and_the_weekdays() {
        let m = december();
        assert_eq!(m.name(), "December 2026");
        assert_eq!(m.weekdays().into_iter().map(|w| w.0).collect::<Vec<_>>(), ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]);
        assert_eq!(Month::new(date(2026, 12, 22), Weekday::Monday).weekdays()[0].0, "Mon");
    }

    #[test]
    fn the_buttons_go_back_and_on_and_home() {
        let mut m = Month::new(date(2026, 12, 31), Weekday::Sunday);
        click(&mut m, Button::Next);
        assert_eq!(m.name(), "January 2027");
        click(&mut m, Button::Next);
        assert_eq!(m.name(), "February 2027", "not skipped for having no 31st");
        assert!(!m.days().iter().any(|d| d.today));
        click(&mut m, Button::Today);
        click(&mut m, Button::Back);
        assert_eq!(m.name(), "November 2026");
        assert!(!m.click(spot(5.0, 100.0)), "a day does nothing yet");
    }

    #[test]
    fn scrolling_goes_a_month_at_a_time() {
        let mut m = december();
        assert!(!m.roll(30.0) && m.roll(30.0));
        assert_eq!(m.name(), "January 2027");
        assert!(!m.roll(30.0) && !m.roll(-30.0), "turning back starts over");
        assert!(m.roll(-30.0));
        assert_eq!(m.name(), "December 2026");
    }

    #[test]
    fn the_ends_of_time_are_no_harm() {
        for day in [Date::MIN, Date::MAX] {
            let mut m = Month::new(day, Weekday::Sunday);
            m.go(-1);
            m.go(1);
            assert_eq!(m.days().len(), 42);
        }
    }

    #[test]
    fn everything_is_inside_it() {
        let m = december();
        let all = m.days().into_iter().map(|d| d.rect).chain(m.weekdays().into_iter().map(|w| w.1)).chain(BUTTONS.map(Button::rect));
        assert!(all.into_iter().all(|r| r.x >= 0.0 && r.y >= 0.0 && r.right() <= SIZE.0 && r.bottom() <= SIZE.1));
    }
}

//! What the clock says, following the desktop's clock settings.
use std::time::Duration;

use jiff::civil::Weekday;
use jiff::Zoned;

use crate::run::output;

/// Looked at least this often, so that it is soon right after a sleep or a
/// change of the time.
const OFTEN: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub twelve: bool,
    pub date: bool,
    pub weekday: bool,
    pub seconds: bool,
}

impl Clock {
    pub fn text(&self, now: &Zoned) -> String {
        let day = match (self.weekday, self.date) {
            (true, true) => "%a %b %-d  ",
            (true, false) => "%a  ",
            (false, true) => "%b %-d  ",
            (false, false) => "",
        };
        let time = match (self.twelve, self.seconds) {
            (true, true) => "%-I:%M:%S %p",
            (true, false) => "%-I:%M %p",
            (false, true) => "%H:%M:%S",
            (false, false) => "%H:%M",
        };
        now.strftime(&format!("{day}{time}")).to_string()
    }

    /// How long to wait before looking again.
    pub fn wait(&self, now: &Zoned) -> Duration {
        let into = Duration::from_nanos(u64::try_from(now.subsec_nanosecond()).unwrap_or(0));
        let gone = into + Duration::from_secs(u64::try_from(now.second()).unwrap_or(0));
        let left = if self.seconds { Duration::from_secs(1).saturating_sub(into) } else { Duration::from_secs(60).saturating_sub(gone) };
        // A little past it, never just short.
        left.min(OFTEN) + Duration::from_millis(5)
    }
}

/// The day weeks start on, from what `locale first_weekday week-1stday`
/// prints: a day's number, counted from the weekday of a date.
pub fn week_start(printed: &str) -> Weekday {
    let mut lines = printed.lines().map(str::trim);
    let first = lines.next().and_then(|l| l.parse::<i8>().ok()).filter(|n| (1..=7).contains(n));
    // Only these two dates are used: a Sunday and a Monday.
    let from = if lines.next() == Some("19971201") { Weekday::Monday } else { Weekday::Sunday };
    from.wrapping_add(first.unwrap_or(1) - 1)
}

pub fn local_week_start() -> Weekday {
    week_start(&output(&["locale", "first_weekday", "week-1stday"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    fn at(h: i8, m: i8, s: i8) -> Zoned {
        date(2026, 12, 5).at(h, m, s, 250_000_000).to_zoned(TimeZone::UTC).unwrap()
    }

    #[test]
    fn follows_the_settings() {
        let c = Clock { twelve: true, date: true, weekday: false, seconds: false };
        assert_eq!(c.text(&at(15, 4, 9)), "Dec 5  3:04 PM");
        assert_eq!(c.text(&at(0, 4, 9)), "Dec 5  12:04 AM");
        assert_eq!(Clock { weekday: true, ..c }.text(&at(9, 4, 9)), "Sat Dec 5  9:04 AM");
        assert_eq!(Clock { twelve: false, seconds: true, ..c }.text(&at(9, 4, 9)), "Dec 5  09:04:09");
        assert_eq!(Clock { twelve: false, date: false, ..c }.text(&at(9, 4, 9)), "09:04");
        assert_eq!(Clock { date: false, weekday: true, seconds: true, ..c }.text(&at(9, 4, 9)), "Sat  9:04:09 AM");
    }

    #[test]
    fn looks_again_when_the_text_changes_or_soon() {
        let c = Clock { twelve: true, date: true, weekday: false, seconds: false };
        assert_eq!(c.wait(&at(9, 4, 58)), Duration::from_millis(1755));
        assert_eq!(c.wait(&at(9, 4, 2)), OFTEN + Duration::from_millis(5));
        assert_eq!(Clock { seconds: true, ..c }.wait(&at(9, 4, 2)), Duration::from_millis(755));
    }

    #[test]
    fn weeks_start_where_the_locale_says() {
        assert_eq!(week_start("1\n19971130"), Weekday::Sunday, "en_US");
        assert_eq!(week_start("2\n19971130"), Weekday::Monday, "en_GB");
        assert_eq!(week_start("1\n19971201"), Weekday::Monday);
        assert_eq!(week_start("7\n19971130"), Weekday::Saturday, "ar_EG");
        for odd in ["", "x\ny", "9\n19971130"] {
            assert_eq!(week_start(odd), Weekday::Sunday, "{odd:?}");
        }
    }
}

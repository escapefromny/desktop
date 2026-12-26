use super::*;
use crate::geometry::spot;
use crate::bluetooth::Wish;
use crate::rows::{Act, Source};

/// Ten to a letter.
pub fn metrics(w: f32, h: f32) -> Metrics {
    let wide = |s: &str| s.chars().count() as f32 * 10.0;
    Metrics { label: Box::new(wide), keys: Box::new(wide), room: rect(0.0, 32.0, w, h) }
}

pub fn item(label: &str) -> Row {
    Row::Item { label: label.into(), keys: String::new(), mark: Mark::None, act: Some(Act::Url(label.into())) }
}

pub fn sub(label: &str, rows: Vec<Row>) -> Row {
    Row::Submenu { label: label.into(), source: Source::Rows(rows) }
}

#[test]
fn as_wide_as_its_widest_row_needs() {
    let m = metrics(1000.0, 800.0);
    let plain = Column::new(vec![item(&"x".repeat(30))], Place::Under(50.0), None, &m);
    assert_eq!(plain.rect, rect(50.0, 32.0, 300.0 + 36.0 + EASE, ROW + 12.0));
    let keyed = Row::Item { label: "x".repeat(30), keys: "Ctrl+C".into(), mark: Mark::Check, act: None };
    let c = Column::new(vec![keyed], Place::Under(50.0), None, &m);
    assert_eq!((c.rect.w, c.gutter), (300.0 + 36.0 + EASE + APART + 60.0 + GUTTER, GUTTER));
    assert_eq!(Column::new(vec![item("a")], Place::Under(0.0), None, &m).rect.w, NARROWEST);
}

#[test]
fn a_long_label_is_cut_but_its_key_is_not() {
    let m = metrics(2000.0, 800.0);
    let wide = |label: usize, keys: &str| {
        let row = Row::Item { label: "x".repeat(label), keys: keys.into(), mark: Mark::None, act: None };
        Column::new(vec![row], Place::Under(0.0), None, &m).rect.w
    };
    assert_eq!(wide(36, ""), LONGEST + 36.0 + EASE, "just fits");
    assert_eq!(wide(200, ""), LONGEST + 36.0 + EASE);
    assert_eq!(wide(200, "Ctrl+C"), LONGEST + 36.0 + EASE + APART + 60.0);
}

#[test]
fn stays_in_the_room() {
    let m = metrics(400.0, 100.0);
    assert_eq!(Column::new(vec![item("a")], Place::Under(390.0), None, &m).rect.right(), 400.0);
    let menu = rect(200.0, 32.0, 180.0, 90.0);
    let row = rect(206.0, 110.0, 168.0, ROW);
    let c = Column::new(vec![item("a"), item("b")], Place::Beside { menu, row }, Some(3), &m);
    assert_eq!(c.rect.right(), menu.x + LAP, "no room on the right, so on the left");
    assert_eq!(c.rect.bottom(), 132.0, "slid up to fit");
    let roomy = Column::new(vec![item("a")], Place::Beside { menu, row: rect(206.0, 64.0, 168.0, ROW) }, None, &metrics(1000.0, 800.0));
    assert_eq!((roomy.rect.x, roomy.row(0).y), (menu.right() - LAP, 64.0), "its first row level with the row it came from");
}

#[test]
fn finds_rows_scrolled_or_not() {
    let rows = vec![item("a"), Row::Separator, item("b"), item("c"), item("d")];
    let mut c = Column::new(rows, Place::Under(0.0), None, &metrics(400.0, 60.0));
    assert_eq!(c.rect.h, 60.0);
    assert_eq!(c.row_at(spot(20.0, 40.0)), Some(0));
    assert_eq!(c.row_at(spot(20.0, 66.0)), Some(1));
    assert_eq!(c.row_at(spot(20.0, 33.0)), None, "the frame");
    assert_eq!(c.row_at(spot(20.0, 200.0)), None);
    c.reveal(4);
    assert_eq!(c.row(4).bottom(), c.rect.bottom() - FRAME);
    c.scroll_by(1000.0);
    assert_eq!(c.row(4).bottom(), c.rect.bottom() - FRAME, "no further than its end");
    c.reveal(0);
    assert_eq!(c.scroll, 0.0);
}

#[test]
fn arrows_show_where_there_is_more_and_cover_the_rows_under_them() {
    let mut c = Column::new((0..10).map(|i| item(&i.to_string())).collect(), Place::Under(0.0), None, &metrics(400.0, 100.0));
    let (top, bottom) = (spot(20.0, 40.0), spot(20.0, 125.0));
    assert_eq!((c.more(), c.arrow_at(top), c.arrow_at(bottom)), ((false, true), 0.0, 1.0));
    assert!(c.row_at(top).is_some() && c.row_at(bottom).is_none());
    c.reveal(5);
    assert_eq!((c.more(), c.arrow_at(top), c.arrow_at(bottom)), ((true, true), -1.0, 1.0));
    assert!(c.row(5).bottom() <= c.rect.bottom() - ARROW, "in full sight");
    c.reveal(9);
    assert_eq!((c.more(), c.arrow_at(top), c.arrow_at(bottom)), ((true, false), -1.0, 0.0));
    assert_eq!(c.arrow_at(spot(500.0, 40.0)), 0.0);
    let short = Column::new(vec![item("a")], Place::Under(0.0), None, &metrics(400.0, 400.0));
    assert_eq!(short.more(), (false, false));
}

#[test]
fn a_head_goes_above_the_rows_and_makes_room() {
    use crate::calendar::{Month, SIZE};
    let month = Month::new(jiff::civil::date(2026, 12, 22), jiff::civil::Weekday::Sunday);
    let mut c = Column::headed(Some(Head::Calendar(month)), vec![item("a")], Place::Under(900.0), None, &metrics(1000.0, 800.0));
    assert_eq!((c.rect.w, c.rect.h, c.rect.right()), (SIZE.0 + 2.0 * FRAME, SIZE.1 + ROW + 2.0 * FRAME, 1000.0));
    let r = c.head_rect();
    assert_eq!(c.row(0).y, r.bottom());
    assert_eq!(c.head_at(spot(r.x + 3.0, r.y + 4.0)).unwrap().1, spot(3.0, 4.0));
    assert_eq!(c.row_at(spot(r.x + 3.0, r.y + 4.0)), None);
    assert!(c.head_at(spot(r.x + 3.0, r.bottom() + 4.0)).is_none());
    assert_eq!(c.row_at(spot(r.x + 3.0, r.bottom() + 4.0)), Some(0));
}

#[test]
fn steps_over_what_cannot_be_chosen() {
    let mut c = Column::new(vec![Row::note("x"), item("a"), Row::Separator, item("b")], Place::Under(0.0), None, &metrics(400.0, 400.0));
    assert_eq!((c.step(true), c.step(false)), (Some(1), Some(3)));
    c.hot = Some(1);
    assert_eq!((c.step(true), c.step(false)), (Some(3), Some(3)));
    c.hot = Some(3);
    assert_eq!(c.step(true), Some(1));
    for rows in [vec![], vec![Row::note("x")]] {
        let c = Column::new(rows, Place::Under(0.0), None, &metrics(400.0, 400.0));
        assert_eq!((c.step(true), c.step(false)), (None, None));
    }
}

#[test]
fn a_switch_stays_put_when_its_devices_go() {
    let act = Act::Bluetooth(Wish::On(false));
    let switch = Row::Switch { label: "Bluetooth".into(), on: true, act: Some(act.clone()) };
    let device = |note: &str| Row::Choice { label: "Headphones".into(), note: note.into(), mark: Mark::None, act: act.clone() };
    let column = |rows| Column::new(rows, Place::Under(0.0), None, &metrics(1000.0, 800.0));
    assert_eq!(column(vec![switch.clone()]).gutter, GUTTER);
    let (short, long) = (column(vec![switch.clone(), device("")]), column(vec![switch, device("Couldn’t Connect")]));
    assert_eq!((short.gutter, short.rect), (GUTTER, long.rect), "a note does not widen it");
}

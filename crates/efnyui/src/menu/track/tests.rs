use super::*;
use crate::geometry::{rect, spot};
use crate::menu::column::{FRAME, ROW};
use crate::menu::testing::*;

/// File: New, Recent > (One, Two), separator, a dimmed row, Close.
/// Edit: asked for. View: Zoom.
pub fn bar() -> Track<Do> {
    let mut t = Track::new(metrics(1000.0, 800.0));
    let file = vec![item("New"), sub("Recent", vec![item("One"), item("Two")]), Row::Separator, Row::note("Dim"), item("Close")];
    let sources = [Source::Rows(file), Source::Ask("k:edit".into()), Source::Rows(vec![item("Zoom")])];
    for (i, source) in sources.into_iter().enumerate() {
        t.titles.push(Title { label: format!("t{i}"), art: (), rect: rect(i as f32 * 50.0, 0.0, 50.0, 32.0), source });
    }
    t
}

pub fn on(t: &Track<Do>, column: usize, row: usize) -> Spot {
    let r = t.columns()[column].row(row);
    spot(r.x + 5.0, r.y + 5.0)
}

pub fn hot(t: &Track<Do>) -> Vec<Option<usize>> {
    t.columns().iter().map(|c| c.hot).collect()
}

pub const FILE: Spot = spot(10.0, 10.0);
pub const EDIT: Spot = spot(60.0, 10.0);
pub const VIEW: Spot = spot(110.0, 10.0);
pub const AWAY: Spot = spot(900.0, 700.0);

#[test]
fn a_click_opens_and_a_second_closes() {
    let mut t = bar();
    assert_eq!(t.moved(FILE, Instant::now()), Effect::Nothing, "hovering a closed bar opens nothing");
    assert_eq!(t.press(FILE), Effect::Redraw);
    assert_eq!(t.release(FILE), Effect::Nothing);
    assert_eq!((t.title(), t.columns().len()), (Some(0), 1));
    assert_eq!(t.press(FILE), Effect::Close);
    assert_eq!((t.title(), t.release(FILE)), (None, Effect::Nothing));
}

#[test]
fn a_press_dragged_to_an_item_chooses_it() {
    let mut t = bar();
    t.press(FILE);
    let p = on(&t, 0, 4);
    t.moved(p, Instant::now());
    assert_eq!(hot(&t), [Some(4)]);
    assert_eq!(t.release(p), Effect::Do(Do::It("Close".into())));
    assert_eq!(t.title(), None);
}

#[test]
fn a_press_dragged_away_closes_but_a_later_release_does_not() {
    let mut t = bar();
    t.press(FILE);
    assert_eq!(t.release(AWAY), Effect::Close);
    t.press(FILE);
    t.release(FILE);
    assert_eq!(t.release(AWAY), Effect::Nothing);
    assert_eq!(t.press(AWAY), Effect::Close);
}

#[test]
fn what_cannot_be_chosen_leaves_the_menu_open() {
    let mut t = bar();
    t.press(FILE);
    t.release(FILE);
    for row in [2, 3] {
        let p = on(&t, 0, row);
        t.moved(p, Instant::now());
        assert_eq!((hot(&t), t.press(p), t.release(p)), (vec![None], Effect::Nothing, Effect::Nothing));
    }
    assert_eq!(t.title(), Some(0));
}

#[test]
fn hovering_switches_and_keeps_the_old_menu_until_the_new_one_comes() {
    let mut t = bar();
    t.press(FILE);
    t.release(FILE);
    let Effect::Fetch { ticket, id } = t.moved(EDIT, Instant::now()) else { panic!() };
    assert_eq!((id.as_str(), t.title(), t.columns().len()), ("k:edit", Some(1), 1));
    // The old menu is only a picture now.
    let p = on(&t, 0, 0);
    assert_eq!((t.moved(p, Instant::now()), t.release(p)), (Effect::Nothing, Effect::Nothing));
    assert!(t.fill(ticket, vec![item("Undo")]));
    assert_eq!((t.columns()[0].rows[0].label(), t.columns()[0].rect.x), ("Undo", 50.0));
    assert!(!t.fill(ticket, vec![item("Again")]), "only once");
}

#[test]
fn a_late_answer_is_dropped() {
    let mut t = bar();
    let Effect::Fetch { ticket, .. } = t.press(EDIT) else { panic!() };
    t.moved(VIEW, Instant::now());
    assert!(!t.fill(ticket, vec![item("Undo")]));
    assert_eq!(t.columns()[0].rows[0].label(), "Zoom");
    let Effect::Fetch { ticket, .. } = t.moved(EDIT, Instant::now()) else { panic!() };
    t.close();
    assert!(!t.fill(ticket, vec![item("Undo")]));
}

#[test]
fn an_empty_menu_says_so() {
    let mut t = bar();
    let Effect::Fetch { ticket, .. } = t.press(EDIT) else { panic!() };
    t.fill(ticket, vec![]);
    assert_eq!(t.columns()[0].rows, [Row::note("No Items")]);
}

#[test]
fn flyouts_open_on_hover_and_close_on_another_row() {
    let mut t = bar();
    let now = Instant::now();
    t.press(FILE);
    t.release(FILE);
    let recent = on(&t, 0, 1);
    assert_eq!(t.moved(recent, now), Effect::Redraw);
    assert_eq!((t.columns().len(), hot(&t)), (2, vec![Some(1), None]));
    assert_eq!(t.moved(spot(recent.x, recent.y + 1.0), now), Effect::Nothing, "still there");
    let two = on(&t, 1, 1);
    t.moved(two, now);
    assert_eq!(hot(&t), [Some(1), Some(1)]);
    // Off every menu the flyout stays, with nothing lit in it.
    t.moved(AWAY, now);
    assert_eq!(hot(&t), [Some(1), None]);
    let new = on(&t, 0, 0);
    t.moved(spot(new.x, new.y), now);
    assert_eq!(hot(&t), [Some(0)]);
}

#[test]
fn crossing_rows_towards_a_flyout_keeps_it_for_a_while() {
    let mut t = bar();
    let now = Instant::now();
    t.press(FILE);
    t.release(FILE);
    let start = on(&t, 0, 1);
    t.moved(start, now);
    // Down and right over the rows below, towards Two.
    let below = spot(start.x + 80.0, start.y + ROW);
    assert_eq!(t.moved(below, now), Effect::Hold);
    assert_eq!((t.columns().len(), hot(&t)), (2, vec![Some(1), None]));
    assert_eq!(t.moved(spot(below.x + 10.0, below.y + 1.0), now + HOLD / 2), Effect::Nothing);
    // It stopped short: what it rests on counts.
    assert_eq!(t.settle(), Effect::Redraw);
    assert_eq!(t.columns().len(), 1);
    assert_eq!(t.settle(), Effect::Nothing);
    // Straight down is not on the way.
    t.moved(start, now);
    t.moved(spot(start.x, start.y + 3.0 * ROW), now);
    assert_eq!(t.columns().len(), 1);
}

#[test]
fn a_flyout_asked_for_twice_is_asked_for_once() {
    let mut t = bar();
    t.titles[0].source = Source::Rows(vec![Row::Submenu { label: "More".into(), source: Source::Ask("g:1".into()) }, item("x")]);
    let now = Instant::now();
    t.press(FILE);
    t.release(FILE);
    let p = on(&t, 0, 0);
    let Effect::Fetch { ticket, .. } = t.moved(p, now) else { panic!() };
    assert_eq!(t.moved(spot(p.x + 1.0, p.y), now), Effect::Nothing);
    assert_eq!((t.press(p), t.release(p)), (Effect::Nothing, Effect::Nothing));
    let gone = on(&t, 0, 1);
    t.moved(gone, now);
    assert!(!t.fill(ticket, vec![item("late")]), "the pointer has moved on");
    let Effect::Fetch { ticket, .. } = t.moved(p, now) else { panic!() };
    assert!(t.fill(ticket, vec![item("in time")]));
    assert_eq!((t.columns().len(), t.columns()[1].parent), (2, Some(0)));
}

#[test]
fn the_keyboard_goes_everywhere() {
    let mut t = bar();
    let now = Instant::now();
    assert_eq!(t.key("down", now), Effect::Nothing, "nothing is open");
    t.press(FILE);
    t.release(FILE);
    t.key("down", now);
    t.key("down", now);
    assert_eq!(hot(&t), [Some(1)]);
    t.key("right", now);
    assert_eq!(hot(&t), [Some(1), Some(0)], "into the flyout, on its first row");
    t.key("left", now);
    assert_eq!(hot(&t), [Some(1)]);
    t.key("down", now);
    assert_eq!(hot(&t), [Some(4)], "over the separator and the dimmed row");
    t.key("home", now);
    assert_eq!(hot(&t), [Some(0)]);
    t.key("end", now);
    assert_eq!(hot(&t), [Some(4)]);
    let Effect::Fetch { ticket, .. } = t.key("right", now) else { panic!() };
    t.fill(ticket, vec![item("Undo")]);
    assert_eq!((t.title(), hot(&t)), (Some(1), vec![Some(0)]));
    t.key("left", now);
    t.key("left", now);
    assert_eq!((t.title(), hot(&t)), (Some(2), vec![Some(0)]), "round the end");
    assert_eq!(t.key("enter", now), Effect::Do(Do::It("Zoom".into())));
    t.press(FILE);
    assert_eq!((t.key("escape", now), t.title()), (Effect::Close, None));
}

#[test]
fn typing_finds_a_row() {
    let mut t = bar();
    let now = Instant::now();
    t.titles[0].source = Source::Rows(vec![item("Save"), item("Select All"), Row::note("Dim"), item("Zoom")]);
    t.press(FILE);
    t.release(FILE);
    t.key("s", now);
    assert_eq!(hot(&t), [Some(0)]);
    t.key("e", now);
    assert_eq!(hot(&t), [Some(1)]);
    assert_eq!(t.key("d", now + 2 * WORD), Effect::Nothing, "dimmed rows are not found");
    t.key("z", now + 4 * WORD);
    assert_eq!(hot(&t), [Some(3)]);
    assert_eq!(t.key("f5", now), Effect::Nothing);
}

#[test]
fn a_tall_menu_scrolls_under_the_pointer() {
    let mut t = bar();
    t.set_room(rect(0.0, 32.0, 1000.0, 5.0 * ROW + 2.0 * FRAME));
    t.titles[0].source = Source::Rows((0..10).map(|i| item(&i.to_string())).collect());
    t.press(FILE);
    t.release(FILE);
    let p = on(&t, 0, 1);
    assert_eq!(t.wheel(p, 2.0 * ROW), Effect::Redraw);
    assert_eq!(hot(&t), [Some(3)]);
    assert_eq!(t.wheel(AWAY, ROW), Effect::Nothing);
}

#[test]
fn resting_on_an_arrow_scrolls_to_the_end_and_stops() {
    let mut t = bar();
    t.set_room(rect(0.0, 32.0, 1000.0, 5.0 * ROW + 2.0 * FRAME));
    t.titles[0].source = Source::Rows((0..10).map(|i| item(&i.to_string())).collect());
    t.press(FILE);
    t.release(FILE);
    assert!(!t.creeps() && t.creep() == Effect::Nothing);
    let r = t.columns()[0].rect;
    t.moved(spot(r.x + 20.0, r.bottom() - 5.0), Instant::now());
    let steps = (0..100).take_while(|_| t.creep() == Effect::Redraw).count();
    assert!((10..100).contains(&steps), "{steps}");
    assert_eq!((t.columns()[0].more(), t.creeps()), ((true, false), false));
}

#[test]
fn a_closed_menu_is_handed_over_once_to_be_seen_out() {
    let mut t = bar();
    t.press(FILE);
    let p = on(&t, 0, 4);
    // Let go without moving there first: it is lit all the same.
    t.release(p);
    let c = t.take_closed().unwrap();
    assert_eq!((c.title, c.chosen, c.columns[0].hot), (0, Some(0), Some(4)));
    assert!(t.take_closed().is_none());
    t.press(VIEW);
    t.key("escape", Instant::now());
    let c = t.take_closed().unwrap();
    assert_eq!((c.title, c.chosen, c.columns.len()), (2, None, 1));
    t.press(FILE);
    t.close();
    assert!(t.take_closed().is_none(), "closed from outside");
}

/// VIEW's menu is a knob over "Speakers" and "Settings".
fn with_knob() -> (Track<Do>, Spot) {
    let mut t = bar();
    t.titles[2].source = knob(0.5);
    t.press(VIEW);
    t.release(VIEW);
    let r = t.columns()[0].head_rect();
    (t, spot(r.x, r.y + 2.0))
}

fn knob(level: f32) -> Source<Do> {
    Source::Headed(Knob(level), vec![item("Speakers"), item("Settings")])
}

fn level(t: &Track<Do>) -> f32 {
    t.columns()[0].head.as_ref().unwrap().0
}

#[test]
fn what_is_held_follows_the_pointer_anywhere() {
    let (mut t, start) = with_knob();
    let now = Instant::now();
    let say = |l| Effect::Say(Do::Level(l));
    assert!(!t.holds());
    assert_eq!(t.press(start), say(0.0));
    assert!(t.holds());
    assert_eq!(t.moved(spot(start.x + KNOB.0 / 4.0, 500.0), now), say(0.25));
    assert_eq!(t.moved(FILE, now), say(0.0), "over another title, which does not open");
    assert_eq!((t.title(), t.left(now), level(&t)), (Some(2), Effect::Nothing, 0.0));
    assert_eq!((t.release(AWAY), t.title()), (Effect::Nothing, Some(2)), "letting go anywhere keeps the menu");
    assert!(!t.holds());
}

#[test]
fn an_open_menu_shows_what_changes() {
    let (mut t, start) = with_knob();
    let p = on(&t, 0, 1);
    t.moved(p, Instant::now());
    t.titles[2].source = knob(0.75);
    t.renew();
    assert_eq!((level(&t), hot(&t)), (0.75, vec![Some(1)]));
    t.press(start);
    t.titles[2].source = knob(0.25);
    t.renew();
    assert_eq!(level(&t), 0.0, "not from under the hand that holds it");
}

/// What a dock has: one title, and its menu over it.
#[test]
fn a_menu_over_one_icon() {
    let now = Instant::now();
    let icon = rect(500.0, 850.0, 60.0, 60.0);
    let mut t = Track::new(metrics(1000.0, 800.0));
    t.above = true;
    t.titles = vec![Title { label: String::new(), art: (), rect: icon, source: Source::Rows(vec![item("New"), sub("Options", vec![item("Keep")]), item("Quit")]) }];
    assert_eq!(t.show(0), Effect::Redraw);
    assert_eq!((t.title(), t.columns()[0].rect.bottom(), hot(&t)), (Some(0), 832.0, vec![None]));
    // There is no other title to go on to.
    for key in ["left", "right"] {
        assert_eq!((t.key(key, now), t.columns().len()), (Effect::Nothing, 1), "{key}");
    }
    t.key("down", now);
    t.key("down", now);
    t.key("right", now);
    assert_eq!(hot(&t), [Some(1), Some(0)]);
    assert_eq!(t.key("right", now), Effect::Nothing);
    t.key("left", now);
    let quit = on(&t, 0, 2);
    t.moved(quit, now);
    assert_eq!(t.release(quit), Effect::Do(Do::It("Quit".into())));
}

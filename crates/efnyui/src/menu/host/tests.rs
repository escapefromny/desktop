//! A host and its popup on gpui's test platform.
use gpui::popup::*;
use gpui::{point, px, AppContext, TestAppContext};

use super::*;
use crate::geometry::{rect, spot};
use crate::menu::leave::BLINK;
use crate::menu::rows::Source;
use crate::menu::testing::{item, metrics, Do};
use crate::menu::track::Title;
use crate::menu::view::{bounds, open};

struct Icon {
    menus: Menus<Do>,
    done: std::rc::Rc<std::cell::RefCell<Vec<Do>>>,
}

impl Host for Icon {
    type Act = Do;

    fn menus(&self) -> &Menus<Do> {
        &self.menus
    }

    fn menus_mut(&mut self) -> &mut Menus<Do> {
        &mut self.menus
    }

    fn perform(&mut self, act: &Do, _: &mut Context<Self>) {
        self.done.borrow_mut().push(act.clone());
    }
}

struct Root;

impl gpui::Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui::IntoElement {
        gpui::div()
    }
}

type Done = std::rc::Rc<std::cell::RefCell<Vec<Do>>>;

/// An icon with its menu, "One" and "Two", up.
fn up(animate: bool, cx: &mut TestAppContext) -> (Entity<Icon>, Done) {
    let done = Done::default();
    let parent = cx.add_window(|_, _| Root);
    let icon = cx.new(|_| {
        let mut track = Track::new(metrics(1000.0, 800.0));
        track.titles = vec![Title { label: String::new(), art: (), rect: rect(0.0, 0.0, 9.0, 9.0), source: Source::Rows(vec![item("One"), item("Two")]) }];
        track.show(0);
        Icon { menus: Menus::new(track, gpui::font("sans-serif"), animate), done: done.clone() }
    });
    let options = PopupOptions {
        parent: parent.into(),
        anchor_rect: bounds(rect(0.0, 0.0, 9.0, 9.0)),
        anchor: PopupAnchor::BottomLeft,
        gravity: PopupGravity::BottomRight,
        constraint_adjustment: PopupConstraintAdjustment::empty(),
        offset: point(px(0.), px(0.)),
        grab: true,
    };
    let opening = cx.update(|cx| open(icon.clone(), (1000.0, 800.0), 0.0, options, cx));
    let host = icon.clone();
    cx.spawn(async move |mut cx| {
        let popup = opening.await.unwrap();
        let view = popup.entity(&cx).unwrap();
        host.update(&mut cx, |host, cx| host.opened(popup, &view, cx));
    })
    .detach();
    cx.run_until_parked();
    assert_eq!(windows(cx), 2);
    (icon, done)
}

fn windows(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.windows().len())
}

/// Lets go over row `i`.
fn choose(icon: &Entity<Icon>, i: usize, cx: &mut TestAppContext) {
    icon.update(cx, |icon, cx| {
        let r = icon.menus.track.columns()[0].row(i);
        let effect = icon.menus.track.release(spot(r.x + 5.0, r.y + 5.0));
        icon.apply(effect, cx);
    });
}

#[gpui::test]
fn a_choice_is_done_after_its_blink_and_the_popup_goes_after_the_fade(cx: &mut TestAppContext) {
    let (icon, done) = up(true, cx);
    choose(&icon, 1, cx);
    // Whoever had it has let go of it: it is there until this is over.
    drop(icon);
    cx.run_until_parked();
    assert!(done.borrow().is_empty());
    cx.executor().advance_clock(BLINK);
    cx.run_until_parked();
    assert_eq!((done.borrow().as_slice(), windows(cx)), (&[Do::It("Two".into())][..], 2));
    cx.executor().advance_clock(FADE);
    cx.run_until_parked();
    assert_eq!((done.borrow().len(), windows(cx)), (1, 1));
}

#[gpui::test]
fn without_animations_all_of_it_is_at_once(cx: &mut TestAppContext) {
    let (icon, done) = up(false, cx);
    choose(&icon, 0, cx);
    cx.run_until_parked();
    assert_eq!((done.borrow().as_slice(), windows(cx)), (&[Do::It("One".into())][..], 1));
}

#[gpui::test]
fn a_popup_that_is_taken_away_closes_the_menu(cx: &mut TestAppContext) {
    let (icon, done) = up(true, cx);
    let popup = icon.read_with(cx, |icon, _| icon.menus.popup).unwrap();
    cx.update_window(popup, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    icon.read_with(cx, |icon, _| assert!(icon.menus.track.title().is_none() && !icon.menus.up()));
    assert!(done.borrow().is_empty());
}

#[gpui::test]
fn escape_fades_and_does_nothing(cx: &mut TestAppContext) {
    let (icon, done) = up(true, cx);
    icon.update(cx, |icon, cx| icon.key("escape", None, cx));
    icon.read_with(cx, |icon, _| assert!(icon.menus.leaving.is_some()));
    cx.executor().advance_clock(FADE);
    cx.run_until_parked();
    assert_eq!((done.borrow().len(), windows(cx)), (0, 1));
}

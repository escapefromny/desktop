//! A tile while it is carried: how it shows, and what interrupts it.
use super::carry::{ORDER, arranged, drags, full, index, keys, lift, on, seam};
use super::*;
use crate::protocol::Drag;

#[test]
fn the_carried_icon_is_at_the_pointer_and_its_tile_is_not_drawn() {
    let mut d = dock(full());
    lift(&mut d, "a");
    d.pointer((300.0, -50.0), true, 0.0);
    let c = d.carried().unwrap();
    assert_eq!((c.at, c.side), ((300.0, -50.0), 48.0));
    // The pointer on the dock magnifies and names nothing meanwhile.
    d.follow(at(&d, 1), 0.0);
    let f = d.frame(1000.0, false);
    assert!(f.label.is_none() && d.ramp.target() == 0.0);
}

#[test]
fn whatever_interrupts_it_puts_it_back() {
    let wider = Screen {
        width: 1920.0,
        ..SCREEN
    };
    type Interrupt = fn(&mut Dock, Screen) -> Vec<Effect>;
    let interruptions: [(&str, Interrupt); 4] = [
        ("closed", |d, _| {
            d.hear(Event::Host(HostMessage::Close), 0.0)
        }),
        ("another screen", |d, s| d.hear(screen(s), 0.0)),
        ("no button held", |d, _| d.pointer((0.0, 0.0), false, 0.0)),
        ("the pointer lost", |d, _| d.cancel(0.0)),
    ];
    for (why, interrupt) in interruptions {
        let mut d = dock(full());
        lift(&mut d, "b");
        d.pointer((640.0, -300.0), true, 0.0);
        let effects = interrupt(&mut d, wider);
        assert!(kinds(&effects).contains(&"land"), "{why}");
        assert!(says(&effects).is_empty(), "{why}");
        assert_eq!(keys(&d), ORDER, "{why}");
        assert!(d.carried().is_none());
        assert!(d.release((640.0, -300.0), 0.0).is_empty(), "{why}");
        // And a press that had not moved yet is forgotten.
        d.press((at(&d, 1), on(&d)), Popup::None);
        interrupt(&mut d, SCREEN);
        let x = at(&d, 1);
        assert!(says(&d.release((x, on(&d)), 0.0)).is_empty(), "{why}");
    }
}

#[test]
fn new_tiles_meanwhile_keep_it_carried_until_it_is_gone() {
    let mut d = dock(full());
    lift(&mut d, "b");
    // An app started: the same drag goes on, in the new order.
    let mut more = full();
    more.insert(6, drags("z", Drag::Pin));
    assert!(d.hear(Event::Tiles(more), 0.0).is_empty());
    assert!(!keys(&d).contains('b') && keys(&d).contains('z'));
    let to = (seam(&d, 3), on(&d));
    d.pointer(to, true, 0.0);
    let _ = d.frame(1000.0, false);
    assert_eq!(d.gap.total(), 54.0);
    assert_eq!(says(&d.release(to, 0.0)), [arranged("b", None)]);
    assert_eq!(keys(&d), "show-apps a c b x y z sep apps s t trash");
    // Unpinned and quit elsewhere: there is nothing left to carry.
    lift(&mut d, "b");
    let mut fewer = full();
    fewer.remove(2);
    assert_eq!(kinds(&d.hear(Event::Tiles(fewer), 0.0)), ["land"]);
    assert!(d.carried().is_none() && d.gap.total() == 0.0);
    assert!(d.release(to, 0.0).is_empty());
}

#[test]
fn the_page_of_a_carried_stack_is_kept() {
    let mut d = dock(full());
    d.hear(Event::Stack(page("s")), 0.0);
    lift(&mut d, "s");
    d.hear(Event::Tiles(full()), 0.0);
    d.cancel(0.0);
    let x = at(&d, index(&d, "s"));
    assert_eq!(kinds(&click(&mut d, x, Popup::None)), ["open-stack"]);
}

#[test]
fn the_shells_gap_and_right_clicks_wait_for_the_drag() {
    let mut d = dock(full());
    lift(&mut d, "b");
    d.hear(Event::Host(HostMessage::Gap(Some(0))), 0.0);
    assert_eq!(d.gap.place(), Some(2), "its own room stays");
    let x = at(&d, 1);
    assert!(d.right_press(x, Popup::None).is_empty());
}

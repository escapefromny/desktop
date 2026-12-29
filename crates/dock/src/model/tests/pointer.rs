//! Presses, right clicks, drops and what a new screen does to what is open.
use super::*;

fn click_tile(d: &mut Dock, i: usize, popup: Popup) -> Vec<Effect> {
    let x = at(d, i);
    click(d, x, popup)
}

#[test]
fn a_stack_opens_above_its_resting_tile_raised_as_it_grew() {
    let mut d = dock(vec![app("a", AppState::Stopped), stack("s")]);
    d.hear(Event::Stack(page("s")), 0.0);
    let rest_x = at(&d, 1);
    d.follow(rest_x, 0.0);
    let _ = d.frame(1000.0, false);
    let Effect::OpenStack(r) = &click(&mut d, rest_x, Popup::None)[0] else {
        panic!()
    };
    let grown = 48.0 * (d.track.tiles[1].1 - 1.0);
    assert!(grown > 30.0);
    assert!(
        (r.tile.0 - rest_x).abs() < 1e-9
            && (r.tile.1 - (800.0 - 4.0 - 6.0 - 24.0 - grown)).abs() < 1e-9
    );
    assert_eq!(
        r.strip,
        [
            d.left(),
            800.0 - (4.0 + 60.0 + 88.0 - 48.0),
            d.track.length,
            104.0
        ]
    );
    assert_eq!(r.page.key, "s");
}

#[test]
fn presses_close_what_is_open_first() {
    let mut d = dock(vec![app("a", AppState::Running), sep("sep"), stack("s")]);
    let x = at(&d, 0);
    let clicked = ProgramMessage::Click { key: "a".into() };
    assert_eq!(
        says(&click(&mut d, x, Popup::None)),
        std::slice::from_ref(&clicked)
    );
    assert_eq!(
        kinds(&click(&mut d, x, Popup::View { closing: false })),
        ["close-view"]
    );
    assert_eq!(kinds(&click(&mut d, x, Popup::Menu)), ["dismiss"]);
    assert_eq!(
        kinds(&click(&mut d, x, Popup::View { closing: true })),
        ["dismiss", "say"]
    );
    assert!(
        click_tile(&mut d, 1, Popup::None).is_empty(),
        "a separator does nothing"
    );
    assert!(
        click(&mut d, -100.0, Popup::None).is_empty() && click(&mut d, 1e9, Popup::None).is_empty()
    );
    assert!(kinds(&d.right_press(x, Popup::Menu)) == ["dismiss"]);
}

#[test]
fn a_menu_opens_only_for_the_tile_last_asked_about() {
    let mut d = dock(vec![
        app("a", AppState::Running),
        app("b", AppState::Running),
    ]);
    let menu = |key: &str| {
        Event::Host(HostMessage::Menu {
            key: key.into(),
            entries: vec![MenuEntry::Separator],
        })
    };
    assert!(d.hear(menu("a"), 0.0).is_empty(), "nobody asked");
    assert_eq!(
        says(&d.right_press(at(&d, 0), Popup::None)),
        [ProgramMessage::AskMenu { key: "a".into() }]
    );
    assert_eq!(
        says(&d.right_press(at(&d, 1), Popup::None)),
        [ProgramMessage::AskMenu { key: "b".into() }]
    );
    assert!(d.hear(menu("a"), 0.0).is_empty(), "b was asked about last");
    let effects = d.hear(menu("b"), 0.0);
    let Some(Effect::OpenMenu { key, anchor, .. }) = effects.first() else {
        panic!("{effects:?}")
    };
    assert_eq!(key, "b");
    assert!(f64::from(anchor.size.width) >= 48.0 && f64::from(anchor.origin.y) < d.height());
    assert!(d.hear(menu("b"), 0.0).is_empty(), "answered once");
    d.right_press(at(&d, 0), Popup::None);
    d.hear(Event::Host(HostMessage::Close), 0.0);
    assert!(d.hear(menu("a"), 0.0).is_empty(), "closed since");
    d.right_press(at(&d, 0), Popup::None);
    click_tile(&mut d, 0, Popup::Menu);
    assert!(
        d.hear(menu("a"), 0.0).is_empty(),
        "a press closed things since"
    );
}

#[test]
fn a_new_screen_closes_what_is_open_and_resizes() {
    let mut d = dock(vec![]);
    assert!(
        d.hear(screen(SCREEN), 0.0).is_empty(),
        "the same screen changes nothing"
    );
    let wider = Screen {
        width: 1920.0,
        ..SCREEN
    };
    assert_eq!(kinds(&d.hear(screen(wider), 0.0)), ["dismiss", "resize"]);
    let scaled = Screen {
        scale: 2.0,
        ..wider
    };
    assert_eq!(kinds(&d.hear(screen(scaled), 0.0)), ["dismiss"]);
    assert_eq!(
        kinds(&d.hear(config(128, true, true), 0.0)),
        ["resize"],
        "taller for a bigger magnification"
    );
    assert!(d.hear(config(128, false, true), 0.0).is_empty());
    let huge = Screen {
        width: 1e300,
        height: 1e300,
        scale: 1e300,
        work: [-5.0, 1e300, 1e300, 1e300],
    };
    d.hear(screen(huge), 0.0);
    let s = d.screen.unwrap();
    assert!(s.width <= 32768.0 && s.scale <= 8.0 && s.work[0] == 0.0 && s.work[1] < s.height);
    assert!(s.work[1] + s.work[3] <= s.height && s.work[3] >= 1.0);
}

#[test]
fn files_drop_only_on_tiles_that_take_them() {
    let mut no = app("b", AppState::Stopped);
    no.kind = Kind::App {
        state: AppState::Stopped,
        files: false,
    };
    let mut d = dock(vec![app("a", AppState::Stopped), no, stack("s")]);
    let files = vec!["/home/x/a b.txt".to_string()];
    let said = says(&d.drop_files(at(&d, 0), files.clone()));
    assert_eq!(
        said,
        [ProgramMessage::DropFiles {
            key: "a".into(),
            files: files.clone()
        }]
    );
    assert!(d.drop_files(at(&d, 1), files.clone()).is_empty());
    assert!(d.drop_files(at(&d, 2), files.clone()).is_empty());
    assert!(d.drop_files(at(&d, 0), vec![]).is_empty());
    assert!(d.drop_files(-5.0, files).is_empty());
}

#[test]
fn a_menu_is_anchored_on_the_icon_as_large_as_it_grows() {
    // At 0 the icon keeps its 48; at 88 the one under the pointer grows
    // to nearly 88 (the pointer is a little off its peak).
    for (magnification, lo, hi) in [(88, 80.0, 88.0), (0, 48.0, 48.0)] {
        let mut d = dock(vec![
            app("a", AppState::Running),
            app("b", AppState::Running),
        ]);
        d.hear(config(magnification, true, true), 0.0);
        let x = at(&d, 1);
        d.follow(x, 0.0);
        // Asked before the icon has grown: anchored where it ends up.
        d.right_press(x, Popup::None);
        let menu = Event::Host(HostMessage::Menu {
            key: "b".into(),
            entries: vec![MenuEntry::Separator],
        });
        let effects = d.hear(menu, 0.0);
        let Some(Effect::OpenMenu { anchor, .. }) = effects.first() else {
            panic!("{effects:?}")
        };
        let (w, h) = (f64::from(anchor.size.width), f64::from(anchor.size.height));
        assert!(w >= lo - 1e-3 && w <= hi + 1e-3 && w == h, "{w} x {h}");
        let bottom = f64::from(anchor.origin.y) + h;
        assert!((bottom - (d.height() - 4.0 - 6.0)).abs() < 1e-3, "{bottom}");
        let centre = f64::from(anchor.origin.x) + w / 2.0;
        assert!((centre - x).abs() < 1.0, "over the pointer: {centre} {x}");
    }
}

#[test]
fn opening_a_stack_forgets_a_menu_asked_for_before() {
    let mut d = dock(vec![app("a", AppState::Running), stack("s")]);
    d.hear(Event::Stack(page("s")), 0.0);
    d.right_press(at(&d, 0), Popup::None);
    assert_eq!(kinds(&click_tile(&mut d, 1, Popup::None)), ["open-stack"]);
    let late = Event::Host(HostMessage::Menu {
        key: "a".into(),
        entries: vec![MenuEntry::Separator],
    });
    assert!(d.hear(late, 0.0).is_empty(), "the stack opened since");
}

#[test]
fn a_stack_not_ready_is_logged_with_its_key_cut() {
    let key = format!("stack:{}", "k".repeat(1 << 20));
    let mut d = dock(vec![stack(&key)]);
    let x = at(&d, 0);
    let out = crate::log::sink::logged(|| assert!(click(&mut d, x, Popup::None).is_empty()));
    assert_eq!(out.lines().count(), 1, "{out:.300}");
    assert!(out.contains("\"stack:kk") && out.contains("is not ready yet"));
    assert!(out.len() <= 2 * crate::log::SHOWN, "{} bytes", out.len());
}

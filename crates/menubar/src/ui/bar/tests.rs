//! The bar's window with real presses, dispatched by gpui on its test
//! platform.
use gpui::{point, size, AppContext, Modifiers, MouseDownEvent, MouseUpEvent, TestAppContext, WindowHandle};

use super::*;

/// Nobody is asked for anything here.
fn doors() -> Doors {
    let (ask, _) = async_channel::unbounded();
    let (tray, _) = async_channel::unbounded();
    let (sound, _) = async_channel::unbounded();
    let (wifi, _) = async_channel::unbounded();
    let (bluetooth, _) = async_channel::unbounded();
    Doors { ask, tray, sound, wifi, bluetooth, host: None }
}

fn click(window: WindowHandle<Bar>, x: f32, cx: &mut TestAppContext) {
    let position = point(px(x), px(BAR / 2.0));
    let (button, modifiers) = (gpui::MouseButton::Left, Modifiers::default());
    cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        let down = MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false };
        window.dispatch_event(gpui::InputEvent::to_platform_input(down), cx);
        let up = MouseUpEvent { button, position, modifiers, click_count: 1 };
        window.dispatch_event(gpui::InputEvent::to_platform_input(up), cx);
    })
    .unwrap();
}

#[gpui::test]
fn the_first_menu_is_as_large_as_the_next(cx: &mut TestAppContext) {
    let window = cx.add_window(|window, cx| Bar::new(doors(), window, cx));
    cx.simulate_window_resize(window.into(), size(px(1280.0), px(BAR)));
    let menu = |cx: &mut TestAppContext| window.read_with(cx, |bar, _| bar.menus.track.columns().first().map(|c| c.rect)).unwrap();
    let skull = START + 5.0;

    click(window, skull, cx);
    let first = menu(cx).expect("the first press opens a menu");
    click(window, skull, cx);
    assert_eq!(menu(cx), None, "the second closes it");
    click(window, skull, cx);
    let next = menu(cx).expect("the third opens it again");

    assert!(first.w > 0.0 && first.h > 0.0, "nothing of {first:?} can be seen");
    assert_eq!(first, next);
}

#[gpui::test]
fn the_users_logo_takes_the_skulls_place_and_gives_it_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logo.svg");
    std::fs::write(&path, r##"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9" fill="#f80"/></svg>"##).unwrap();
    let window = cx.add_window(|window, cx| Bar::new(doors(), window, cx));
    let mut follow = |logo: Option<std::path::PathBuf>| {
        window
            .update(cx, |bar, window, cx| {
                bar.follow_prefs(Prefs { logo, ..bar.prefs.clone() }, cx);
                window.refresh();
                let first = &bar.menus.track.titles[0];
                (first.art.clone(), first.rect, art::draw(&first.art, &bar.pictures, &bar.look(cx)).is_some())
            })
            .unwrap()
    };
    let (skull, place, _) = follow(None);
    assert_eq!(skull, Art::Skull);
    let (logo, there, drawn) = follow(Some(path));
    assert!(matches!(logo, Art::Logo(_)) && drawn, "{logo:?}");
    assert_eq!(there, place, "nothing moves");
    assert_eq!(follow(Some("/no/such/picture".into())).0, Art::Skull);
    assert_eq!(follow(None).0, Art::Skull);
}

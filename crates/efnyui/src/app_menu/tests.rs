//! The button and its menu in a window on gpui's test platform.
use gpui::{actions, point, KeyBinding, Menu, MenuItem, Modifiers, TestAppContext, VisualTestContext};

use super::*;
use crate::menu::rows::Row;
use crate::menu::leave::{BLINK, FADE};

actions!(app_menu_tests, [Open, Save, Close, Settings]);

/// A window with a button, something else in it, and what was done.
struct Root {
    menu: Entity<AppMenu>,
    focus: FocusHandle,
    did: Vec<&'static str>,
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let did = |what: &'static str| move |root: &mut Root, cx: &mut Context<Root>| { root.did.push(what); cx.notify() };
        let (open, settings) = (did("open"), did("settings"));
        div()
            .size_full()
            .track_focus(&self.focus)
            .key_context("Root")
            .on_action(cx.listener(move |root, _: &Open, _, cx| open(root, cx)))
            .on_action(cx.listener(move |root, _: &Settings, _, cx| settings(root, cx)))
            .on_key_down(cx.listener(|root, _, _, _| root.did.push("key")))
            .on_mouse_down(MouseButton::Left, cx.listener(|root, _, _, _| root.did.push("press")))
            .child(button(&self.menu, div().id("menu").size(px(20.0)), window, cx))
    }
}

fn window(cx: &mut TestAppContext) -> (Entity<Root>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.bind_keys([KeyBinding::new("ctrl-o", Open, Some("Root"))]);
        cx.set_menus([
            Menu::new("Program").items([MenuItem::action("Settings…", Settings)]),
            Menu::new("File").items([MenuItem::action("Open", Open), MenuItem::separator(), MenuItem::action("Save", Save)]),
            Menu::new("Empty").disabled(true),
        ]);
    });
    let (root, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Root { menu: cx.new(|cx| AppMenu::new(window, cx)), focus, did: vec![] }
    });
    // The bare test window is not in use, in which no menu stays up.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (root, cx)
}

fn on_button() -> gpui::Point<Pixels> {
    point(px(10.0), px(10.0))
}

/// Opens the menu, with the button let go on it again.
fn open(cx: &mut VisualTestContext) {
    cx.simulate_click(on_button(), Modifiers::default());
    cx.run_until_parked();
}

fn is_open(root: &Entity<Root>, cx: &mut VisualTestContext) -> bool {
    root.read_with(cx, |root, cx| root.menu.read(cx).is_open())
}

/// The middle of row `i` of the menu that many deep.
fn on_row(root: &Entity<Root>, depth: usize, i: usize, cx: &mut VisualTestContext) -> gpui::Point<Pixels> {
    let r = root.read_with(cx, |root, cx| root.menu.read(cx).menus.track.columns()[depth].row(i));
    point(px(r.x + r.w / 2.0), px(r.y + r.h / 2.0))
}

fn later(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(BLINK);
    cx.run_until_parked();
    cx.executor().advance_clock(FADE);
    cx.run_until_parked();
}

#[gpui::test]
fn it_has_the_menus_and_under_them_the_programs_own_items(cx: &mut TestAppContext) {
    let (root, cx) = window(cx);
    open(cx);
    root.read_with(cx, |root, cx| {
        let rows = &root.menu.read(cx).menus.track.columns()[0].rows;
        assert_eq!(rows.iter().map(Row::label).collect::<Vec<_>>(), ["File", "Empty", "", "Settings…"]);
        assert_eq!(rows.iter().map(Row::live).collect::<Vec<_>>(), [true, false, false, true]);
        let Row::Submenu { source: Source::Rows(file), .. } = &rows[0] else { panic!("{rows:?}") };
        assert!(matches!(&file[0], Row::Item { keys, act: Some(_), .. } if keys == if cfg!(target_os = "macos") { "⌃O" } else { "Ctrl+O" }));
        assert!(!file[2].live(), "nobody does that now");
    });
}

#[gpui::test]
fn what_is_chosen_is_done_by_what_had_the_keyboard(cx: &mut TestAppContext) {
    let (root, cx) = window(cx);
    open(cx);
    let file = on_row(&root, 0, 0, cx);
    cx.simulate_mouse_move(file, None, Modifiers::default());
    cx.run_until_parked();
    let first = on_row(&root, 1, 0, cx);
    cx.simulate_click(first, Modifiers::default());
    later(cx);
    assert_eq!(root.read_with(cx, |root, _| root.did.clone()), ["open"]);
    assert!(!is_open(&root, cx));
    cx.update(|window, cx| assert!(root.read(cx).focus.is_focused(window)));
}

#[gpui::test]
fn it_can_be_used_with_the_keyboard_alone_once_it_is_open(cx: &mut TestAppContext) {
    let (root, cx) = window(cx);
    open(cx);
    cx.simulate_keystrokes("end enter");
    later(cx);
    assert_eq!(root.read_with(cx, |root, _| root.did.clone()), ["settings"]);
}

#[gpui::test]
fn a_press_beside_it_closes_it_and_does_nothing_else(cx: &mut TestAppContext) {
    let (root, cx) = window(cx);
    open(cx);
    cx.simulate_click(point(px(600.0), px(500.0)), Modifiers::default());
    later(cx);
    assert!(!is_open(&root, cx));
    assert!(root.read_with(cx, |root, _| root.did.is_empty()));
    // And then the window is itself again.
    cx.simulate_click(point(px(600.0), px(500.0)), Modifiers::default());
    cx.simulate_keystrokes("a");
    assert_eq!(root.read_with(cx, |root, _| root.did.clone()), ["press", "key"]);
}

#[gpui::test]
fn its_button_closes_it_too(cx: &mut TestAppContext) {
    let (root, cx) = window(cx);
    open(cx);
    assert!(is_open(&root, cx));
    open(cx);
    later(cx);
    assert!(!is_open(&root, cx));
}

#[gpui::test]
fn it_goes_when_another_window_is_in_use(cx: &mut TestAppContext) {
    let (root, cx) = window(cx);
    open(cx);
    cx.deactivate_window();
    later(cx);
    assert!(!is_open(&root, cx));
    assert!(root.read_with(cx, |root, _| root.did.is_empty()));
}

#[gpui::test]
fn it_stays_inside_the_window(cx: &mut TestAppContext) {
    let (root, cx) = window(cx);
    cx.simulate_resize(gpui::size(px(240.0), px(90.0)));
    open(cx);
    let r = root.read_with(cx, |root, cx| root.menu.read(cx).menus.track.columns()[0].rect);
    assert!(r.x >= 0.0 && r.right() <= 240.0 && r.bottom() <= 90.0, "{r:?}");
}

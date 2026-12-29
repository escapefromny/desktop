//! A tile's menu, from the right click to the command.
use efnyui::geometry::{Spot, spot};
use efnyui::menu::host::Host;
use efnyui::menu::leave::{BLINK, FADE};

use super::*;

fn item(label: &str) -> MenuEntry {
    let command = serde_json::json!({"kind": "launch-action", "action": label});
    MenuEntry::Item {
        label: label.into(),
        command: command.as_object().cloned().unwrap(),
        checked: false,
        sensitive: true,
    }
}

impl Shown {
    /// Right-clicks tile `i`, and its menu comes: the menu.
    fn menu(&self, i: usize, cx: &mut TestAppContext) -> Entity<TileMenu> {
        let (x, y) = self.at(i, cx);
        let press = MouseDownEvent {
            position: point(px(x as f32), px(y as f32)),
            button: MouseButton::Right,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        };
        let there = MouseMoveEvent {
            position: press.position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        self.send(there, cx);
        self.send(press, cx);
        let entries = vec![
            item("New Window"),
            MenuEntry::Submenu {
                label: "Options".into(),
                items: vec![item("Keep in Dock")],
            },
            item("Quit"),
        ];
        let key = self.dock.read_with(cx, |d, _| d.dock.tiles[i].key.clone());
        let said = Event::Host(HostMessage::Menu { key, entries });
        cx.update_window(self.window.into(), |_, window, cx| {
            self.dock.update(cx, |d, cx| d.hear(said, Some(window), cx));
        })
        .unwrap();
        cx.run_until_parked();
        self.dock.read_with(cx, |d, _| match &d.popup {
            Some(Open::Menu(_, menu)) => menu.clone(),
            _ => panic!("no menu"),
        })
    }

    fn state(&self, cx: &mut TestAppContext) -> Popup {
        self.dock.read_with(cx, |d, cx| d.popup_state(cx))
    }
}

/// Over row `i` of column `c`.
fn over(menu: &TileMenu, c: usize, i: usize) -> Spot {
    let r = menu.menus.track.columns()[c].row(i);
    spot(r.x + 5.0, r.y + 5.0)
}

fn choose(menu: &Entity<TileMenu>, c: usize, i: usize, cx: &mut TestAppContext) {
    menu.update(cx, |m, cx| {
        // As it is at rest, whatever this machine's setting.
        m.menus.animate = true;
        let p = over(m, c, i);
        let effect = m.menus.track.release(p);
        m.apply(effect, cx);
    });
}

#[gpui::test]
fn a_right_click_opens_a_menu_over_the_icon(cx: &mut TestAppContext) {
    let shown = shown(cx);
    let menu = shown.menu(1, cx);
    assert_eq!((shown.windows(cx), shown.state(cx)), (2, Popup::Menu));
    let (tile, _) = shown.at(1, cx);
    menu.read_with(cx, |m, _| {
        let r = m.menus.track.columns()[0].rect;
        assert!(
            (f64::from(r.x + r.w / 2.0) - tile).abs() < 30.0,
            "{r:?} is not over {tile}"
        );
        assert!(
            f64::from(r.bottom()) < SCREEN.height - 48.0,
            "{r:?} is on the icon"
        );
        assert!(f64::from(r.y) > SCREEN.work[1], "{r:?} is on the bar");
    });
}

#[gpui::test]
fn what_is_chosen_in_a_flyout_is_said_and_the_menu_fades(cx: &mut TestAppContext) {
    let shown = shown(cx);
    let menu = shown.menu(0, cx);
    menu.update(cx, |m, cx| {
        let p = over(m, 0, 1);
        let effect = m.menus.track.moved(p, Instant::now());
        m.apply(effect, cx);
        let [first, fly] = m.menus.track.columns() else {
            panic!("no flyout")
        };
        assert!(fly.rect.x >= first.rect.right() - 5.0, "beside it");
    });
    choose(&menu, 1, 0, cx);
    drop(menu);
    // On its way out it keeps nothing on the dock from being pressed.
    assert_eq!(shown.state(cx), Popup::View { closing: true });
    cx.executor().advance_clock(BLINK + FADE);
    cx.run_until_parked();
    assert_eq!(shown.windows(cx), 1);
    let said = shown.said(cx);
    let commands: Vec<_> = said.iter().filter(|l| l.contains("Keep in Dock")).collect();
    assert_eq!(commands.len(), 1, "{said:?}");
    assert!(commands[0].contains("\"command\""), "{said:?}");
}

#[gpui::test]
fn a_choice_is_not_lost_when_the_menu_is_taken_away_at_once(cx: &mut TestAppContext) {
    let shown = shown(cx);
    let menu = shown.menu(0, cx);
    choose(&menu, 0, 2, cx);
    drop(menu);
    // The host has every menu closed, before the blink is over.
    let close = Event::Host(HostMessage::Close);
    cx.update_window(shown.window.into(), |_, window, cx| {
        shown
            .dock
            .update(cx, |d, cx| d.hear(close, Some(window), cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(shown.windows(cx), 1);
    cx.executor().advance_clock(BLINK + FADE);
    cx.run_until_parked();
    let said = shown.said(cx);
    assert_eq!(
        said.iter().filter(|l| l.contains("Quit")).count(),
        1,
        "{said:?}"
    );
}

//! The dock's window with real pointer events, dispatched by gpui on its
//! test platform, so that its listeners and the carried tile's window run.
use std::io::Write;
use std::sync::{Arc, Mutex};

use gpui::{InputEvent, Modifiers, MouseExitEvent, MouseUpEvent, TestAppContext, point};

use super::*;
use crate::protocol::{AppState, Config, Drag, HostMessage, OUTBOX_LEN, Screen, Tile as Sent};

/// What the dock writes to its host.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<u8>>>);

impl Write for Said {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

const SCREEN: Screen = Screen {
    width: 1280.0,
    height: 800.0,
    scale: 1.0,
    work: [0.0, 32.0, 1280.0, 704.0],
};

/// A shown dock, its window, and what it says once it is dropped.
struct Shown {
    dock: Entity<DockView>,
    window: WindowHandle<DockView>,
    said: Said,
    writer: std::thread::JoinHandle<()>,
}

fn tiles() -> Event {
    let app = |key: &str| Sent::App {
        key: key.into(),
        name: key.into(),
        icon: String::new(),
        state: AppState::Stopped,
        normalize: false,
        files: false,
        drag: Drag::Pinned,
    };
    let mut pictures = Default::default();
    Event::Tiles(crate::model::tile::prepare(
        &[app("a"), app("b"), app("c")],
        1.0,
        &mut pictures,
    ))
}

fn shown(cx: &mut TestAppContext) -> Shown {
    let said = Said::default();
    let (outbox, writer) = Outbox::start(said.clone(), OUTBOX_LEN);
    let window = cx.add_window(|_, _| DockView::new(outbox, Rc::default(), Instant::now()));
    let dock = window.root(cx).unwrap();
    dock.update(cx, |d, _| {
        let config = Config {
            icon_size: 48,
            magnification: 88,
            show_indicators: true,
            animate_opening: true,
        };
        d.window = Some(window);
        for event in [
            Event::Host(HostMessage::Config(config)),
            Event::Host(HostMessage::Screen(SCREEN)),
            tiles(),
        ] {
            d.dock.hear(event, 0.0);
        }
    });
    Shown {
        dock,
        window,
        said,
        writer: writer.unwrap(),
    }
}

impl Shown {
    fn send(&self, e: impl InputEvent, cx: &mut TestAppContext) {
        cx.update_window(self.window.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(e.to_platform_input(), cx);
        })
        .expect("the dock is open");
        cx.run_until_parked();
    }

    /// The resting middle of tile `i`, in the window.
    fn at(&self, i: usize, cx: &mut TestAppContext) -> (f64, f64) {
        self.dock.read_with(cx, |d, _| {
            let x = d.dock.left() + (d.dock.track.edge(i) + d.dock.track.edge(i + 1)) / 2.0;
            (x, d.dock.height() - 30.0)
        })
    }

    fn press(&self, (x, y): (f64, f64), cx: &mut TestAppContext) {
        let e = MouseDownEvent {
            position: point(px(x as f32), px(y as f32)),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        };
        self.send(e, cx);
    }

    fn drag(&self, (x, y): (f64, f64), cx: &mut TestAppContext) {
        let e = MouseMoveEvent {
            position: point(px(x as f32), px(y as f32)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        };
        self.send(e, cx);
    }

    fn release(&self, (x, y): (f64, f64), cx: &mut TestAppContext) {
        let e = MouseUpEvent {
            position: point(px(x as f32), px(y as f32)),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
        };
        self.send(e, cx);
    }

    fn windows(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| cx.windows().len())
    }

    /// Closes the dock; the lines it wrote, but for those about its shape.
    fn said(self, cx: &mut TestAppContext) -> Vec<String> {
        let all = self.all_said(cx).into_iter();
        all.filter(|l| !l.contains(r#""type":"shape""#)).collect()
    }

    fn all_said(self, cx: &mut TestAppContext) -> Vec<String> {
        let Shown {
            dock,
            window,
            said,
            writer,
        } = self;
        drop(dock);
        window
            .update(cx, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        writer.join().unwrap();
        let bytes = said.0.lock().unwrap().clone();
        let text = String::from_utf8(bytes).unwrap();
        text.lines().map(Into::into).collect()
    }
}

#[gpui::test]
fn the_host_hears_of_its_shape_once(cx: &mut TestAppContext) {
    let s = shown(cx);
    s.window
        .update(cx, |_, window, _| window.refresh())
        .unwrap();
    cx.run_until_parked();
    let said = s.all_said(cx);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(r#""type":"shape""#));
}

#[gpui::test]
fn a_click_acts_when_it_is_let_go(cx: &mut TestAppContext) {
    let s = shown(cx);
    let b = s.at(1, cx);
    s.press(b, cx);
    s.drag((b.0 + 3.0, b.1), cx);
    s.release((b.0 + 3.0, b.1), cx);
    assert_eq!(s.windows(cx), 1, "nothing was lifted");
    assert_eq!(s.said(cx), [r#"{"key":"b","type":"click"}"#]);
}

#[gpui::test]
fn a_tile_dragged_above_the_window_is_shown_there_and_removed(cx: &mut TestAppContext) {
    let s = shown(cx);
    let b = s.at(1, cx);
    s.press(b, cx);
    s.drag((b.0 + 10.0, b.1), cx);
    assert_eq!(s.windows(cx), 2, "the icon has a window of its own");
    s.drag((b.0, -300.0), cx);
    assert!(
        s.dock
            .read_with(cx, |d, _| d.dock.carried().unwrap().removes)
    );
    s.release((b.0, -300.0), cx);
    assert_eq!(s.windows(cx), 1, "which goes with the drop");
    assert_eq!(s.said(cx), [r#"{"key":"b","type":"remove"}"#]);
}

#[gpui::test]
fn a_tile_dragged_along_the_dock_is_arranged(cx: &mut TestAppContext) {
    let s = shown(cx);
    let (a, c) = (s.at(0, cx), s.at(2, cx));
    s.press(c, cx);
    s.drag((c.0 - 10.0, c.1), cx);
    s.drag((a.0 - 20.0, a.1), cx);
    s.release((a.0 - 20.0, a.1), cx);
    assert_eq!(s.windows(cx), 1);
    assert_eq!(s.said(cx), [r#"{"key":"c","before":"a","type":"arrange"}"#]);
}

#[gpui::test]
fn losing_the_pointer_puts_the_tile_back_and_closes_its_window(cx: &mut TestAppContext) {
    let s = shown(cx);
    let b = s.at(1, cx);
    s.press(b, cx);
    // Let go before the icon's window is even up: it must not stay behind.
    cx.update_window(s.window.into(), |_, window, cx| {
        let e = MouseMoveEvent {
            position: point(px(b.0 as f32), px(-300.0)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(e.to_platform_input(), cx);
        let e = MouseExitEvent {
            position: point(px(b.0 as f32), px(-300.0)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(e.to_platform_input(), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(s.windows(cx), 1);
    assert_eq!(s.dock.read_with(cx, |d, _| d.dock.tiles.len()), 3);
    assert!(s.said(cx).is_empty());
}

mod menus;

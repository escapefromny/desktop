//! Outbound drags through a real (test) window, so that gpui's own dispatch
//! runs the listeners. The test platform refuses every native drag, so what
//! follows an accepted one is tested from the state it leaves.
use gpui::{
    FileDropEvent, InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    TestAppContext, WindowHandle, point, px,
};

use super::drag::files;
use super::*;
use crate::art::picture;
use crate::protocol::OUTBOX_LEN;
use crate::stack::tests::{page, row, view};

fn window(fan: bool, cx: &mut TestAppContext) -> WindowHandle<StackView> {
    let view = view(page(3, fan, false));
    cx.add_window(|_, cx| StackView {
        glass: Glass::default(),
        view,
        epoch: Instant::now(),
        outbox: Outbox::start(std::io::sink(), OUTBOX_LEN).0,
        focus: cx.focus_handle(),
        placed: false,
        drag_payload: None,
        platform_dragging: false,
        dismissed: false,
    })
}

fn send(w: WindowHandle<StackView>, e: impl InputEvent, cx: &mut TestAppContext) {
    cx.update_window(w.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        window.dispatch_event(e.to_platform_input(), cx);
    })
    .expect("the window is open");
}

fn press_and_move(
    w: WindowHandle<StackView>,
    from: (f64, f64),
    steps: &[f64],
    cx: &mut TestAppContext,
) {
    let at = |dx: f64| point(px((from.0 + dx) as f32), px(from.1 as f32));
    send(
        w,
        MouseDownEvent {
            position: at(0.0),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        },
        cx,
    );
    for dx in steps {
        send(
            w,
            MouseMoveEvent {
                position: at(*dx),
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            },
            cx,
        );
    }
}

fn cell() -> (f64, f64) {
    let v = view(page(3, false, false));
    let Body::Grid(g) = v.body() else { panic!() };
    let l = g.layout();
    (l.x + l.cells_left + 10.0, l.y + l.cells_top + 10.0)
}

/// Handing the drag over dispatches a mouse move, whose listeners update
/// the view: it must not be being updated already.
#[gpui::test]
fn dragging_an_item_out_hands_the_drag_over_without_updating_the_view_twice(
    cx: &mut TestAppContext,
) {
    // In one jump, and slowly: past gpui's own threshold before ours.
    for steps in [&[-20.0][..], &[-4.0, -20.0]] {
        for (fan, from) in [(true, row(0)), (false, cell())] {
            let w = window(fan, cx);
            press_and_move(w, from, steps, cx);
            w.update(cx, |s, _, cx| {
                assert!(s.view.closing(), "fan {fan}, {steps:?}: the drag began");
                assert!(!cx.has_active_drag(), "a refused drag is dropped");
                assert!(!s.dragging(), "and nothing waits for its end");
            })
            .expect("the window is open while it closes");
        }
    }
}

#[gpui::test]
fn a_dismissed_stack_goes_once_its_drag_ends(cx: &mut TestAppContext) {
    let w = window(true, cx);
    w.update(cx, |s, window, cx| {
        s.platform_dragging = true;
        s.dismiss_after_drag(window, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    assert!(
        w.update(cx, |s, _, _| s.dragging()).expect("still open"),
        "the drag's source must outlive the dismissal"
    );
    send(w, FileDropEvent::Ended, cx);
    assert!(w.update(cx, |_, _, _| ()).is_err(), "the window is gone");
}

#[test]
fn a_drag_shows_the_items_icon_centred_under_the_pointer() {
    let icon = picture(image::RgbaImage::new(2, 2));
    let dragged = |icon| Dragged {
        path: "/d/0".into(),
        directory: false,
        icon,
    };
    let with = files(dragged(Some((icon.clone(), 69.0))));
    assert_eq!(with.entries(), [("/d/0".into(), false)]);
    let shown = with.image().expect("a picture");
    assert!(std::sync::Arc::ptr_eq(shown.image(), &icon));
    assert_eq!(shown.size(), gpui::size(px(69.0), px(69.0)));
    assert_eq!(shown.offset_from_pointer(), point(px(-34.5), px(-34.5)));
    assert_eq!(files(dragged(None)).image(), None);
}

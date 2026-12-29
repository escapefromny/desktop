//! Hands the pointer to the menus' host, from their popup and from the window
//! with the titles.
use std::time::Instant;

use gpui::{
    canvas, prelude::*, App, DispatchPhase, Entity, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, ScrollDelta, ScrollEvent,
};

use super::column::ROW;
use super::host::Host;
use super::track::{Effect, Track};
use crate::geometry::spot;

/// Hears the pointer wherever it goes, for a window whose top is `top` in the
/// titles' coordinates. A drag from a title is heard by that title's window
/// even over the menu, so both windows do the same with what they hear.
/// `main`: this is the titles' window.
pub fn listen<H: Host>(host: Entity<H>, top: f32, main: bool) -> impl IntoElement {
    let at = move |p: Point<Pixels>| spot(f32::from(p.x), f32::from(p.y) + top);
    canvas(|_, _, _| (), move |_, (), window, _| {
        let h = host.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                h.update(cx, |h, cx| h.press(at(e.position), main, window, cx));
            }
        });
        let h = host.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                tell(&h, cx, |t| t.release(at(e.position)));
            }
        });
        let h = host.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                tell(&h, cx, |t| t.moved(at(e.position), Instant::now()));
            }
        });
        let h = host.clone();
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                tell(&h, cx, |t| t.left(Instant::now()));
            }
        });
        let h = host.clone();
        window.on_mouse_event(move |e: &ScrollEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                let dy = match e.delta {
                    ScrollDelta::Pixels(d) => f32::from(d.y),
                    ScrollDelta::Lines(d) => d.y * ROW,
                };
                tell(&h, cx, |t| t.wheel(at(e.position), -dy));
                if main {
                    h.update(cx, |h, cx| h.scroll(at(e.position), -dy, cx));
                }
            }
        });
    })
    .absolute()
    .size_full()
}

fn tell<H: Host>(host: &Entity<H>, cx: &mut App, what: impl FnOnce(&mut Track<H::Act>) -> Effect<H::Act>) {
    host.update(cx, |host, cx| {
        let effect = what(&mut host.menus_mut().track);
        host.apply(effect, cx);
        host.creep(cx);
    });
}

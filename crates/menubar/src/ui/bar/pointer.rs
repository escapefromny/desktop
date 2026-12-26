//! Hands the pointer to the bar, from both of its windows.
use std::time::Instant;

use gpui::{
    canvas, prelude::*, App, DispatchPhase, Entity, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, ScrollDelta, ScrollEvent,
};

use super::Bar;
use crate::column::ROW;
use crate::geometry::spot;
use crate::track::{Effect, Track};

/// Hears the pointer wherever it goes, for a window whose top is `top` in the
/// bar's coordinates. A drag from a title is heard by the bar's window even
/// over the menu, so both windows do the same with what they hear.
pub fn listen(bar: Entity<Bar>, top: f32, main: bool) -> impl IntoElement {
    let at = move |p: Point<Pixels>| spot(f32::from(p.x), f32::from(p.y) + top);
    canvas(|_, _, _| (), move |_, (), window, _| {
        let b = bar.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                b.update(cx, |b, cx| b.press(at(e.position), main, window, cx));
            }
        });
        let b = bar.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                tell(&b, cx, |t| t.release(at(e.position)));
            }
        });
        let b = bar.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                tell(&b, cx, |t| t.moved(at(e.position), Instant::now()));
            }
        });
        let b = bar.clone();
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                tell(&b, cx, |t| t.left(Instant::now()));
            }
        });
        let b = bar.clone();
        window.on_mouse_event(move |e: &ScrollEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                let dy = match e.delta {
                    ScrollDelta::Pixels(d) => f32::from(d.y),
                    ScrollDelta::Lines(d) => d.y * ROW,
                };
                tell(&b, cx, |t| t.wheel(at(e.position), -dy));
                if main {
                    b.update(cx, |b, cx| b.scroll(at(e.position), -dy, cx));
                }
            }
        });
    })
    .absolute()
    .size_full()
}

fn tell(bar: &Entity<Bar>, cx: &mut App, what: impl FnOnce(&mut Track) -> Effect) {
    bar.update(cx, |bar, cx| {
        let effect = what(&mut bar.track);
        bar.apply(effect, cx);
        bar.creep(cx);
    });
}

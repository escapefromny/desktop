//! The dock window's frame and the pointer on it.
use super::super::carry;
use super::shape::Tell;
use super::*;
use crate::stack::glass::Glass;
use efnyui::theme::Theme;

impl DockView {
    fn press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (x, popup) = (f64::from(e.position.x), self.popup_state(cx));
        let effects = match e.button {
            MouseButton::Left => self.dock.press((x, f64::from(e.position.y)), popup),
            MouseButton::Right => self.dock.right_press(x, popup),
            _ => return,
        };
        self.run(effects, Some(window), cx);
    }

    fn dropped(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        let mut files = vec![];
        for p in paths.paths() {
            match p.to_str() {
                Some(path) => files.push(path.to_string()),
                None => log::once(
                    "drop path",
                    "skipped a dropped file whose path is not UTF-8 (logged once)",
                ),
            }
        }
        let effects = self
            .dock
            .drop_files(f64::from(window.mouse_position().x), files);
        self.run(effects, Some(window), cx);
    }
}

impl Render for DockView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = !matches!(
            self.popup_state(cx),
            Popup::None | Popup::View { closing: true }
        );
        let glass = Glass::of(&Theme::get(cx));
        self.dock.light = glass.light;
        let mut frame = self.dock.frame(self.now(), busy);
        if !self.carrying.shown {
            // Its own window is not up yet.
            let carried = self.dock.carried();
            frame
                .icons
                .extend(carried.and_then(|c| carry::icon(&c, 0.0)));
        }
        if frame.moving {
            window.request_animation_frame();
        }
        if self.region != Some(frame.region) {
            self.region = Some(frame.region);
            window.set_input_region(Some(&[frame.region]));
        }
        if let Some(back) = frame.back {
            match self.shape.drawn(back, self.now()) {
                Tell::Now(message) => self.outbox.send(&message),
                Tell::Later => window.request_animation_frame(),
                Tell::Nothing => {}
            }
        }
        let label = frame.label.clone();
        div()
            .id("dock")
            .size_full()
            .on_mouse_move(cx.listener(|d, e: &MouseMoveEvent, _, cx| {
                let now = d.now();
                d.dock.follow(f64::from(e.position.x), now);
                cx.notify();
            }))
            .on_hover(cx.listener(|d, over: &bool, _, cx| {
                if !over {
                    let now = d.now();
                    d.dock.leave(now);
                    cx.notify();
                }
            }))
            .on_any_mouse_down(cx.listener(|d, e, window, cx| d.press(e, window, cx)))
            .on_drop(
                cx.listener(|d, paths: &ExternalPaths, window, cx| d.dropped(paths, window, cx)),
            )
            .child(paint::frame(frame, glass))
            .child(self.pointer_listener(cx))
            .children(label.map(|(text, x, y)| paint::label(text, x, y, &glass)))
    }
}

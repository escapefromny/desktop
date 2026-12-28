//! The dock window's frame and the pointer on it.
use super::*;

impl DockView {
    fn press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (x, popup) = (f64::from(e.position.x), self.popup_state(cx));
        let effects = match e.button {
            MouseButton::Left => self.dock.press(x, popup),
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
        let frame = self.dock.frame(self.now(), busy);
        if frame.moving {
            window.request_animation_frame();
        }
        if self.region != Some(frame.region) {
            self.region = Some(frame.region);
            window.set_input_region(Some(&[frame.region]));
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
            .child(paint::frame(frame))
            .children(label.map(|(text, x, y)| {
                // A wide centred box, so the label needs no measuring.
                let wide = 1000.0;
                div()
                    .absolute()
                    .left(px((x - wide / 2.0) as f32))
                    .top(px(y as f32 - 26.))
                    .w(px(wide as f32))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(rgba(0x1E1E_1EE6))
                            .text_color(gpui::white())
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .whitespace_nowrap()
                            .child(SharedString::from(text)),
                    )
            }))
    }
}

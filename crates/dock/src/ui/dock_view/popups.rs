//! The one popup: a menu or a stack's view, opened, tracked and dismissed.
use efnyui::theme::Theme;
use gpui::Bounds;

use super::*;
use crate::stack::glass::Glass;

impl DockView {
    /// Takes the popup away at once, and any on its way, keeping a stack
    /// surface alive invisibly only while a native Wayland file drag uses it.
    pub(super) fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.asked += 1;
        match self.popup.take() {
            Some(Open::View(w, v)) if v.read(cx).dragging() => {
                let _ = w.update(cx, |_, window, cx| {
                    v.update(cx, |s, cx| s.dismiss_after_drag(window, cx));
                });
            }
            Some(p) => {
                let _ = p.window().update(cx, |_, window, _| window.remove_window());
            }
            None => {}
        }
    }

    pub(super) fn in_view(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut StackView, &mut Window, &mut Context<StackView>),
    ) {
        if let Some(Open::View(w, v)) = &self.popup {
            let v = v.clone();
            let _ = w.update(cx, |_, window, cx| v.update(cx, |s, cx| f(s, window, cx)));
        }
    }

    pub(super) fn open_menu(
        &mut self,
        key: String,
        entries: Vec<MenuEntry>,
        icon: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let (Some(parent), Some(screen)) = (self.window, self.dock.screen) else {
            return;
        };
        self.dismiss(cx);
        // Asked for off the UI thread, and each time, as they may change.
        let looks = cx.background_executor().spawn(async {
            menu::Looks {
                font: fonts::options().font_family.clone(),
                animate: fonts::animates(),
            }
        });
        let over = menu::Over {
            icon,
            dock_height: self.dock.height(),
            screen,
        };
        let (outbox, mine) = (self.outbox.clone(), self.asked + 1);
        let opening = cx.spawn(async move |_, cx| {
            let looks = looks.await;
            let made = parent.update(cx, |d, window, cx| {
                (d.asked == mine).then(|| {
                    let menu =
                        cx.new(|_| TileMenu::new(key, &entries, over, looks, window, outbox));
                    menu::open(menu, over, parent.into(), cx)
                })
            });
            made.ok().flatten()
        });
        self.track(
            opening,
            |h, cx| Some(Open::Menu(h.into(), menu::opened(h, cx)?)),
            cx,
        );
    }

    pub(super) fn open_stack(&mut self, request: StackRequest, cx: &mut Context<Self>) {
        let Some(parent) = self.window else { return };
        self.dismiss(cx);
        let (page, tile, screen) = (request.page.clone(), request.tile, request.screen);
        let (dock, grid) = self.dock.opacities();
        let glass = Glass::of(&Theme::get(cx)).at(dock, grid);
        // Its text and turned icons take a while: made off the UI thread.
        let body = cx
            .background_executor()
            .spawn(async move { first_body(&page, tile, &screen).inked(&glass) });
        let (height, outbox, mine) = (self.dock.height(), self.outbox.clone(), self.asked + 1);
        let opening = cx.spawn(async move |this, cx| {
            let body = body.await;
            let open = |d: &mut DockView, cx: &mut Context<DockView>| {
                (d.asked == mine)
                    .then(|| stack::open(request, body, glass, parent.into(), height, outbox, cx))
            };
            this.update(cx, open).ok().flatten()
        });
        self.track(
            opening,
            |h, cx| {
                let any: AnyWindowHandle = h.into();
                let view = any
                    .update(cx, |root, _, _| root.downcast::<StackView>().ok())
                    .ok()??;
                Some(Open::View(any, view))
            },
            cx,
        );
    }

    /// Records the popup `opening` makes, unless another was asked for by
    /// the time it is up.
    pub(super) fn track<V: 'static + Render>(
        &mut self,
        opening: Task<Option<Task<gpui::Result<WindowHandle<V>>>>>,
        record: impl FnOnce(WindowHandle<V>, &mut Context<Self>) -> Option<Open> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.asked += 1;
        let mine = self.asked;
        cx.spawn(async move |this, cx| {
            let Some(window) = opening.await else { return };
            let handle: WindowHandle<V> = match window.await {
                Ok(handle) => handle,
                Err(e) => {
                    log::line(format_args!("could not open a popup: {e:#}"));
                    return;
                }
            };
            let _ = this.update(cx, |d, cx| {
                let any: AnyWindowHandle = handle.into();
                match (d.asked == mine).then(|| record(handle, cx)).flatten() {
                    Some(open) => d.popup = Some(open),
                    None => {
                        let _ = any.update(cx, |_, window, _| window.remove_window());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

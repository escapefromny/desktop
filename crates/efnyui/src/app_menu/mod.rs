//! A program's menus where no menu bar shows them: behind one button in its
//! title bar, as GNOME's own programs have theirs. They are what the program
//! gave gpui with `set_menus`, which on Linux only keeps them.
//!
//! They are drawn in the program's own window, since gpui has popups only on
//! Wayland. In a window with less room than they need they scroll.
use gpui::prelude::*;
use gpui::{anchored, canvas, deferred, div, font, point, px, svg, AnyWindowHandle, App, Bounds, Context, Div, Entity, FocusHandle};
use gpui::{Hsla, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Stateful, Subscription, Window};

use crate::geometry::{rect, spot, Rect};
use crate::keys;
use crate::menu::column::Metrics;
use crate::menu::host::{Host, Menus};
use crate::menu::listen::listen;
use crate::menu::rows::Source;
use crate::menu::track::{Title, Track};
use crate::menu::view::{drawn, typed};
use crate::style;
use crate::theme::Theme;

mod rows;

use rows::{Choice, Rows};

/// Between the button and its menu, and the menu and the window's edges.
const APART: f32 = 4.0;

/// The menu of one window.
pub struct AppMenu {
    menus: Menus<Choice>,
    /// What can be chosen now.
    rows: Rows,
    window: AnyWindowHandle,
    focus: FocusHandle,
    /// What had the keyboard before the menu, and does what is chosen.
    before: Option<FocusHandle>,
    /// Where its button is in the window.
    button: Rect,
    _left: Subscription,
}

impl std::fmt::Debug for AppMenu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppMenu").field("menus", &self.menus).field("button", &self.button).finish_non_exhaustive()
    }
}

impl AppMenu {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> AppMenu {
        let font = font(".SystemUIFont");
        let ruler = |size| style::ruler(window.text_system().clone(), font.clone(), size);
        let track = Track::new(Metrics { label: ruler(style::MENU_SIZE), keys: ruler(style::KEYS_SIZE), room: Rect::default() });
        // A menu does not stay up in a window that is not in use.
        let left = cx.observe_window_activation(window, |menu, window, cx| {
            if !window.is_window_active() && menu.is_open() {
                menu.key("escape", None, cx);
            }
        });
        let animate = !cx.reduce_motion();
        AppMenu {
            menus: Menus::inside(track, font, animate),
            rows: Rows::default(),
            window: window.window_handle(),
            focus: cx.focus_handle(),
            before: None,
            button: Rect::default(),
            _left: left,
        }
    }

    pub fn is_open(&self) -> bool {
        self.menus.track.title().is_some()
    }

    /// The window without its shadow, under the button.
    fn room(&self, window: &Window) -> Rect {
        let edge = f32::from(window.client_inset().unwrap_or_default()) + APART;
        let all = window.viewport_size();
        let top = self.button.bottom() + APART;
        rect(edge, top, (f32::from(all.width) - 2.0 * edge).max(0.0), (f32::from(all.height) - edge - top).max(0.0))
    }

    /// The button was pressed.
    fn open(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let before = window.focused(cx);
        let mut rows = Rows::default();
        let shown = rows.of(&cx.get_menus().unwrap_or_default(), &|action| {
            let can = before.as_ref().map_or_else(|| window.is_action_available(action, cx), |f| window.is_action_available_in(action, f, cx));
            let keys = match &before {
                Some(f) => window.highest_precedence_binding_for_action_in(action, f),
                None => window.highest_precedence_binding_for_action(action),
            };
            (can, keys.as_ref().map(keys::written).unwrap_or_default())
        });
        if shown.is_empty() {
            return;
        }
        let room = self.room(window);
        let track = &mut self.menus.track;
        track.set_room(room);
        track.titles = vec![Title { label: String::new(), art: (), rect: self.button, source: Source::<Choice>::Rows(shown) }];
        self.rows = rows;
        self.before = before;
        window.focus(&self.focus, cx);
        self.press(spot(e.position.x.into(), e.position.y.into()), true, window, cx);
    }
}

impl Host for AppMenu {
    type Act = Choice;

    fn menus(&self) -> &Menus<Choice> {
        &self.menus
    }

    fn menus_mut(&mut self) -> &mut Menus<Choice> {
        &mut self.menus
    }

    fn closed(&mut self, cx: &mut Context<Self>) {
        let (window, menu, before) = (self.window, self.focus.clone(), self.before.take());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| match before {
                _ if !menu.is_focused(window) => {}
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            });
        });
    }

    fn perform(&mut self, act: &Choice, cx: &mut Context<Self>) {
        let Some(action) = self.rows.actions.get(act.0).map(|a| a.boxed_clone()) else { return };
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| window.dispatch_action(action, cx));
        });
    }
}

/// Three lines, which is how such a button looks everywhere.
pub fn picture(side: Pixels, color: impl Into<Hsla>) -> impl IntoElement {
    svg().data(include_bytes!("../../art/menu.svg").as_slice()).size(side).flex_none().text_color(color.into())
}

/// Makes `face` the button of `menu`. It is the program's own, to go with the
/// others in its title bar.
pub fn button(menu: &Entity<AppMenu>, face: Stateful<Div>, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let (place, pressed) = (menu.clone(), menu.clone());
    face.relative()
        .child(
            canvas(
                move |b: Bounds<Pixels>, _, cx| {
                    let at = rect(b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into());
                    place.update(cx, |menu, _| menu.button = at);
                },
                |_, (), _, _| (),
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            pressed.update(cx, |menu, cx| menu.open(e, window, cx));
        })
        .children(layer(menu, window, cx))
}

/// The open menu, over all of the window: it has every press and key.
fn layer(menu: &Entity<AppMenu>, window: &mut Window, cx: &mut App) -> Option<impl IntoElement> {
    let m = menu.read(cx);
    if !m.is_open() && m.menus.leaving.is_none() {
        return None;
    }
    let (theme, all, open) = (Theme::get(cx), window.viewport_size(), m.is_open());
    let panels = drawn(&m.menus, 0.0, &theme, window);
    let (focus, words, host) = (m.focus.clone(), m.menus.font.clone(), menu.clone());
    let over = div()
        .id("efnyui-app-menu")
        .relative()
        .w(all.width)
        .h(all.height)
        .font(words)
        .text_size(px(style::MENU_SIZE))
        .text_color(theme.text)
        .children(panels)
        // One on its way out is only looked at.
        .when(open, |over| {
            over.occlude()
                .cursor_default()
                .track_focus(&focus)
                .on_key_down(move |e: &KeyDownEvent, _, cx| {
                    cx.stop_propagation();
                    typed(&host, e, cx);
                })
                .on_any_mouse_down(|_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_move(|_, _, cx| cx.stop_propagation())
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(listen(menu.clone(), 0.0, true))
        });
    Some(deferred(anchored().position(point(px(0.), px(0.))).child(over)).with_priority(1))
}

#[cfg(test)]
mod tests;

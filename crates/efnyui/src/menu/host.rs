//! Keeps a program's menus going: carries out what tracking them asks for,
//! sees a closed one out, and has what was chosen done.
use std::time::Instant;

use gpui::{AnyWindowHandle, Context, Entity, Font, Window, WindowHandle};

use super::leave::{Leaving, FADE};
use super::rows::Acts;
use super::track::{Effect, Track, CREEP, HOLD};
use super::view::MenuView;
use crate::geometry::Spot;

/// A program's menus.
#[derive(Debug)]
pub struct Menus<A: Acts> {
    pub track: Track<A>,
    pub font: Font,
    /// A closed menu blinks and fades, rather than being gone at once.
    pub animate: bool,
    /// The menu that just closed, on its way out.
    pub leaving: Option<Leaving<A>>,
    popup: Option<AnyWindowHandle>,
    /// They are drawn in the window with the titles, and have no popup.
    inside: bool,
    /// A menu is scrolling under a resting pointer.
    creeping: bool,
}

impl<A: Acts> Menus<A> {
    pub fn new(track: Track<A>, font: Font, animate: bool) -> Self {
        Menus { track, font, animate, leaving: None, popup: None, inside: false, creeping: false }
    }

    /// For a window that draws them itself, with [`super::view::drawn`].
    pub fn inside(track: Track<A>, font: Font, animate: bool) -> Self {
        Menus { inside: true, ..Menus::new(track, font, animate) }
    }

    /// Whether they can be seen: their popup may not be there yet, or no longer.
    pub fn up(&self) -> bool {
        self.inside || self.popup.is_some()
    }
}

/// Whoever has the menus.
pub trait Host: Sized + 'static {
    type Act: Acts;

    fn menus(&self) -> &Menus<Self::Act>;

    fn menus_mut(&mut self) -> &mut Menus<Self::Act>;

    /// Does what was chosen.
    fn perform(&mut self, act: &Self::Act, cx: &mut Context<Self>);

    /// Gets the rows of submenu `id`, and gives them to [`Track::fill`] with
    /// `ticket`.
    fn fetch(&mut self, _ticket: u64, _id: String) {}

    /// Something was done with the menu left open, and may show in it.
    fn said(&mut self, _cx: &mut Context<Self>) {}

    /// The open menu just closed, and what was chosen is yet to be done.
    fn closed(&mut self, _cx: &mut Context<Self>) {}

    /// The menus may be in another state now.
    fn stirred(&mut self) {}

    /// Pressed at `p`; `main`: in the window with the titles, not the popup.
    fn press(&mut self, p: Spot, _main: bool, _window: &mut Window, cx: &mut Context<Self>) {
        let menus = self.menus_mut();
        let effect = menus.track.press(p);
        if menus.track.title().is_some() {
            // The popup of a menu still fading serves this one.
            menus.leaving = None;
        }
        self.apply(effect, cx);
    }

    /// Scrolled in the window with the titles.
    fn scroll(&mut self, _p: Spot, _dy: f32, _cx: &mut Context<Self>) {}

    fn apply(&mut self, effect: Effect<Self::Act>, cx: &mut Context<Self>) {
        match effect {
            Effect::Nothing => return,
            Effect::Redraw => {}
            Effect::Fetch { ticket, id } => self.fetch(ticket, id),
            Effect::Hold => {
                cx.spawn(async move |host, cx| {
                    cx.background_executor().timer(HOLD).await;
                    let _ = host.update(cx, |host, cx| {
                        let effect = host.menus_mut().track.settle();
                        host.apply(effect, cx);
                    });
                })
                .detach();
                return;
            }
            Effect::Do(act) => self.see_out(Some(act), cx),
            Effect::Say(act) => {
                self.perform(&act, cx);
                self.said(cx);
            }
            Effect::Close => self.see_out(None, cx),
        }
        self.stirred();
        cx.notify();
    }

    /// Lets the menu that just closed blink and fade, and does `act` between.
    fn see_out(&mut self, act: Option<Self::Act>, cx: &mut Context<Self>) {
        self.closed(cx);
        let menus = self.menus_mut();
        let shown = menus.animate && menus.up();
        let Some(menu) = menus.track.take_closed().filter(|_| shown) else {
            if let Some(act) = act {
                self.perform(&act, cx);
            }
            return self.dismiss(cx);
        };
        let leaving = Leaving { menu, since: Instant::now() };
        let (since, wait) = (leaving.since, leaving.wait());
        menus.leaving = Some(leaving);
        // Held on to, or a host that is only there for its menu would go with
        // it, and `act` not be done.
        let host = cx.entity();
        cx.spawn(async move |_, cx| {
            if let Some(act) = act {
                cx.background_executor().timer(wait).await;
                host.update(cx, |host, cx| {
                    host.perform(&act, cx);
                    cx.notify();
                });
            }
            cx.background_executor().timer(FADE).await;
            host.update(cx, |host, cx| {
                // Unless another menu opened, or it closed, meanwhile.
                if host.menus_mut().leaving.take_if(|l| l.since == since).is_some() {
                    host.dismiss(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Scrolls for as long as the pointer rests on a menu's arrow.
    fn creep(&mut self, cx: &mut Context<Self>) {
        let menus = self.menus_mut();
        if menus.creeping || !menus.track.creeps() {
            return;
        }
        menus.creeping = true;
        cx.spawn(async move |host, cx| {
            loop {
                cx.background_executor().timer(CREEP).await;
                let on = host.update(cx, |host, cx| {
                    let menus = host.menus_mut();
                    menus.creeping = menus.track.creep() == Effect::Redraw;
                    cx.notify();
                    menus.creeping
                });
                if !on.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Takes the popup away. Later, because its own event may have asked.
    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.menus_mut().leaving = None;
        if let Some(popup) = self.menus_mut().popup.take() {
            cx.defer(move |cx| {
                let _ = popup.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    /// The popup is up; when it goes for any reason, so does the menu.
    fn opened(&mut self, popup: WindowHandle<MenuView<Self>>, view: &Entity<MenuView<Self>>, cx: &mut Context<Self>) {
        let popup = popup.into();
        self.menus_mut().popup = Some(popup);
        if self.menus().track.title().is_none() {
            // Closed again before it was up.
            self.dismiss(cx);
        }
        cx.observe_release(view, move |host, _, cx| {
            let menus = host.menus_mut();
            if menus.popup == Some(popup) {
                menus.popup = None;
                menus.leaving = None;
                menus.track.close();
                cx.notify();
            }
        })
        .detach();
    }

    fn paste(&mut self, text: &str, cx: &mut Context<Self>) {
        let effect = self.menus_mut().track.paste(text);
        self.apply(effect, cx);
    }

    fn key(&mut self, key: &str, typed: Option<&str>, cx: &mut Context<Self>) {
        let effect = self.menus_mut().track.type_key(key, typed, Instant::now());
        self.apply(effect, cx);
    }
}

#[cfg(test)]
mod tests;

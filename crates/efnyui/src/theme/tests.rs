use std::cell::Cell;
use std::rc::Rc;

use gpui::{div, rgb, Context, IntoElement, Render, TestAppContext, Window};

use super::color::{contrast, mix};
use super::*;

const PURPLE: u32 = 0x91_41AC;

/// Every kind of desktop there can be, with an accent.
fn desktops(accent: Option<Rgba>) -> Vec<System> {
    let mut all = vec![];
    for scheme in [Scheme::Light, Scheme::Dark] {
        for contrast in [false, true] {
            for kde in [None, Some(kde::Colors::breeze(scheme))] {
                all.push(System { scheme, accent, contrast, kde });
            }
        }
    }
    all
}

/// `c` as it looks on `ground`.
fn over(c: Rgba, ground: Rgba) -> Rgba {
    Rgba { a: 1.0, ..mix(ground, Rgba { a: 1.0, ..c }, c.a) }
}

#[test]
fn text_can_be_read_on_every_desktop() {
    for system in desktops(None) {
        let t = Theme::of(&system);
        assert!(contrast(over(t.text, t.fill), t.fill) >= 7.0, "{system:?}");
        assert!(contrast(over(t.faint, t.fill), t.fill) >= 3.0, "{system:?}");
        assert!(contrast(over(t.edge, t.fill), t.fill) > 1.1, "{system:?}");
        assert_eq!(t.fill.a, 1.0);
    }
}

#[test]
fn the_highlight_is_exactly_the_accent() {
    // Not one of GNOME's nine.
    let odd = rgb(0x7F_FF3A);
    for system in desktops(Some(odd)) {
        assert_eq!(Theme::of(&system).hot, odd);
    }
}

#[test]
fn a_kde_scheme_is_used_as_it_is() {
    let colors = kde::Colors { window: rgb(0xFD_F6E3), text: rgb(0x58_6E75), selected: rgb(0x00_2B36), ..kde::Colors::breeze(Scheme::Light) };
    let t = Theme::of(&System { scheme: Scheme::Light, kde: Some(colors), ..System::default() });
    assert_eq!((t.fill, t.text, t.on_hot, t.hot), (colors.window, colors.text, colors.selected, colors.selection));
}

#[test]
fn a_switch_shows_on_the_highlight_too() {
    for system in desktops(Some(rgb(PURPLE))) {
        let t = Theme::of(&system);
        assert_ne!(t.switch(true, true), t.hot);
        assert_eq!(t.switch(true, false), t.hot);
        assert_ne!(t.switch(false, true), t.switch(true, true));
    }
}

/// Counts how often it is drawn, and keeps what with.
struct Painted(Rc<Cell<(usize, Option<Theme>)>>);

impl Render for Painted {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.set((self.0.get().0 + 1, Some(Theme::get(cx))));
        div()
    }
}

#[gpui::test]
fn open_windows_are_drawn_again_only_if_it_is_another(cx: &mut TestAppContext) {
    let seen = Rc::new(Cell::new((0, None)));
    let (_, cx) = cx.add_window_view(|_, _| Painted(seen.clone()));
    cx.run_until_parked();
    assert_eq!(seen.get().1, Some(Theme::default()));
    let light = Theme::of(&System { scheme: Scheme::Light, accent: Some(rgb(PURPLE)), ..System::default() });
    cx.update(|_, cx| light.set(cx));
    cx.run_until_parked();
    let (times, with) = seen.get();
    assert_eq!(with, Some(light));
    cx.update(|_, cx| light.set(cx));
    cx.run_until_parked();
    assert_eq!(seen.get().0, times);
}

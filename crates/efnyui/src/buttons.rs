//! A window's buttons, for programs that draw their own title bar: where the
//! desktop has them, and as the extension has GTK draw them
//! (`extension/resources/window-buttons/gtk-4.0`, whose pictures these are).
//! They need neither the extension nor anything else of ours to be there.
//!
//! On macOS the system draws them, and there are none here.
use gpui::prelude::*;
use gpui::{div, px, rgb, svg, AnyElement, App, Decorations, MouseButton, Pixels, Rgba, SharedString, Window, WindowButton, WindowButtonLayout, WindowControls};

use crate::theme::color::mix;

/// What can be clicked of each: they are this far apart.
pub const SIZE: Pixels = px(20.0);
const CIRCLE: Pixels = px(12.0);
/// How much black is in one that is pressed.
const PRESSED: f32 = 0.15;
/// What is left of them in a window that is not in use: GNOME has it so for
/// all of a title bar.
const FADED: f32 = 0.5;
/// What to leave beside them, for the first circle to be as far from the
/// window's edge as GTK has it.
pub const INSET: Pixels = px(5.0);

/// The pointer is over any of them.
const ALL: &str = "efnyui-window-buttons";

/// The buttons at each end of a title bar, from left to right.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ends {
    pub left: Vec<WindowButton>,
    pub right: Vec<WindowButton>,
}

impl Ends {
    /// Those for the program to draw now: none if the system does.
    pub fn of(window: &Window, cx: &App) -> Ends {
        if cfg!(target_os = "macos") || window.window_decorations() == Decorations::Server {
            return Ends::default();
        }
        Ends::laid_out(cx.button_layout(), window.window_controls())
    }

    fn laid_out(layout: Option<WindowButtonLayout>, can: WindowControls) -> Ends {
        let usable = |side: [Option<WindowButton>; 3]| {
            let does = |button: &WindowButton| match button {
                WindowButton::Minimize => can.minimize,
                WindowButton::Maximize => can.maximize,
                WindowButton::Close => true,
            };
            side.into_iter().flatten().filter(does).collect()
        };
        // A desktop that does not say has them where most do.
        let layout = layout.unwrap_or(WindowButtonLayout {
            left: [None; 3],
            right: [Some(WindowButton::Minimize), Some(WindowButton::Maximize), Some(WindowButton::Close)],
        });
        Ends { left: usable(layout.left), right: usable(layout.right) }
    }
}

/// A circle, and the line around it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    fill: Rgba,
    ring: Rgba,
}

impl Paint {
    fn of([fill, ring]: [u32; 2]) -> Paint {
        Paint { fill: rgb(fill), ring: rgb(ring) }
    }

    fn pressed(self) -> Paint {
        let darker = |c| mix(c, rgb(0), PRESSED);
        Paint { fill: darker(self.fill), ring: darker(self.ring) }
    }
}

/// In a window that is not in use, on a light desktop and on a dark one.
const AWAY: [[u32; 2]; 2] = [[0xD4_D4D4, 0xBD_BDBD], [0x54_5454, 0x47_4747]];

/// A button's colours, its picture, and what that is drawn in.
fn look(button: WindowButton) -> (Paint, &'static [u8], Rgba) {
    macro_rules! picture {
        ($name:literal) => {
            include_bytes!(concat!("../../../extension/resources/window-buttons/gtk-4.0/", $name, ".svg"))
        };
    }
    match button {
        WindowButton::Close => (Paint::of([0xFF_5F57, 0xE2_463F]), picture!("close"), rgb(0x80_302C)),
        WindowButton::Minimize => (Paint::of([0xFE_BC2E, 0xE1_A116]), picture!("minimize"), rgb(0x7F_5E17)),
        WindowButton::Maximize => (Paint::of([0x28_C840, 0x12_AC28]), picture!("zoom"), rgb(0x14_6420)),
    }
}

/// Draws one end's buttons, if there are any, on what is `dark` or not.
/// `close` is done instead of closing the window, so that the program can
/// say what that is.
pub fn draw(end: &[WindowButton], dark: bool, window: &Window, close: impl Fn(&mut Window, &mut App) + Clone + 'static) -> Option<AnyElement> {
    if end.is_empty() {
        return None;
    }
    let active = window.is_window_active();
    let buttons = end.iter().map(|&button| {
        let (paint, picture, ink) = look(button);
        let shown = if active { paint } else { Paint::of(AWAY[usize::from(dark)]) };
        let (close, pressed) = (close.clone(), paint.pressed());
        let own = SharedString::from(format!("{ALL}-{}", button.id()));
        div()
            .id(button.id())
            .group(own.clone())
            .debug_selector(|| format!("window-{}", button.id()))
            .size(SIZE)
            .flex()
            .items_center()
            .justify_center()
            // Not the title bar's, which would move the window.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, window, cx| match button {
                WindowButton::Close => close(window, cx),
                WindowButton::Minimize => window.minimize_window(),
                WindowButton::Maximize => window.zoom_window(),
            })
            .child(
                div()
                    .id("circle")
                    .size(CIRCLE)
                    .rounded_full()
                    .border_1()
                    .bg(shown.fill)
                    .border_color(shown.ring)
                    .group_hover(ALL, move |s| s.bg(paint.fill).border_color(paint.ring))
                    .group_active(own, move |s| s.bg(pressed.fill).border_color(pressed.ring))
                    .child(svg().data(picture).absolute().top(px(-1.0)).left(px(-1.0)).size(CIRCLE).text_color(ink).invisible().group_hover(ALL, |s| s.visible())),
            )
    });
    let all = div().when(mouse_is_inside(window), |all| all.group(ALL)).when(!active, |all| all.opacity(FADED)).flex().flex_none().children(buttons);
    Some(all.into_any_element())
}

/// Does what a double click on a title bar does on this desktop.
pub fn double_click(window: &Window) {
    if cfg!(target_os = "macos") {
        window.titlebar_double_click();
    } else {
        window.zoom_window();
    }
}

/// Whether the pointer being over something means anything. gpui goes on with
/// the last place it saw the pointer, which after that has left can be a
/// button. The Mac draws its own buttons and cannot tell us.
pub fn mouse_is_inside(window: &Window) -> bool {
    cfg!(target_os = "macos") || window.is_window_hovered()
}

#[cfg(test)]
mod tests {
    use super::*;
    use WindowButton::{Close, Maximize, Minimize};

    fn ends(left: &[WindowButton], right: &[WindowButton], can: WindowControls) -> Ends {
        let side = |buttons: &[WindowButton]| std::array::from_fn(|i| buttons.get(i).copied());
        Ends::laid_out(Some(WindowButtonLayout { left: side(left), right: side(right) }), can)
    }

    #[test]
    fn they_are_where_the_desktop_has_them() {
        let all = WindowControls::default();
        for (left, right) in [(&[Close, Minimize, Maximize][..], &[][..]), (&[Close], &[Minimize, Maximize]), (&[], &[Close]), (&[], &[])] {
            assert_eq!(ends(left, right, all), Ends { left: left.into(), right: right.into() });
        }
        assert_eq!(Ends::laid_out(None, all), Ends { left: vec![], right: vec![Minimize, Maximize, Close] });
    }

    #[test]
    fn there_are_none_that_would_do_nothing() {
        let can = WindowControls { minimize: false, maximize: false, ..WindowControls::default() };
        assert_eq!(ends(&[Close, Minimize, Maximize], &[], can).left, [Close]);
    }

    /// The extension's stylesheet is where the colours are from.
    #[test]
    fn they_have_the_colours_that_gtks_have() {
        let css = include_str!("../../../extension/resources/window-buttons/gtk-4.0/window-buttons.css");
        let defined = |name: &str| {
            let line = css.lines().find_map(|l| l.strip_prefix(&format!("@define-color {name} #"))).unwrap();
            rgb(u32::from_str_radix(line.trim_end_matches(';'), 16).unwrap())
        };
        let named = |name: &str| Paint { fill: defined(name), ring: defined(&format!("{name}_ring")) };
        assert_eq!(look(Close).0, named("efny_close"));
        assert_eq!(look(Minimize).0, named("efny_minimize"));
        assert_eq!(look(Maximize).0, named("efny_zoom"));
        assert_eq!(AWAY.map(Paint::of), [named("efny_backdrop_light"), named("efny_backdrop_dark")]);
        assert!(css.contains(&format!("black, {PRESSED})")));
        for button in [Close, Minimize, Maximize] {
            let (_, picture, ink) = look(button);
            let ink = format!("{:08x}", u32::from(ink));
            assert!(String::from_utf8_lossy(picture).to_lowercase().contains(&ink[..6]), "{button:?}");
        }
    }
}

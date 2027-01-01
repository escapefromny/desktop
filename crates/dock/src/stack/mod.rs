//! An open stack: the fan or the grid, laid out and moved without gpui's
//! windows. Bodies are built off the UI thread (their text and the fan's
//! turned icons take time); `ui::stack` shows them in a see-through popup.

pub mod fan;
pub mod glass;
pub mod grid;
pub mod ops;
pub mod view;

#[cfg(test)]
pub(crate) mod tests;

/// Something that can be pressed: a row or cell (the control comes after
/// the last item), or Back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Item(usize),
    Back,
}

/// Files' own "forward" arrow is the theme's; this one is ours.
pub const ARROW: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M9 2.5 15 8l-6 5.5v-3.3C5.300 10.200 2.900 11.300 1 14c.3-4.700 3.100-8 8-8.300z"/></svg>"#;

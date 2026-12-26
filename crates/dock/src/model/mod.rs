//! The dock's state and what happens to it, without gpui's windows: the
//! host's messages and the pointer go in, effects for the UI to carry out
//! come out. `ui` is the thin part that draws it and opens the windows.

pub mod dock;
pub mod frame;
pub mod menu;
mod pointer;
pub mod screen;
pub mod tile;

#[cfg(test)]
mod tests;

pub use dock::{Dock, Effect, Popup, StackRequest};

//! EscapeFromNY's dock, run by the GNOME Shell extension as a process of its
//! own. [`protocol`] is how the two talk (`PROTOCOL.md` beside this crate);
//! [`link`] is the program's end of the pipes; [`model`] the dock's state;
//! [`geometry`] its layout and motion, ported from the extension; [`art`]
//! its pictures, made off the UI thread; [`stack`] an open stack; [`ui`]
//! the windows.

pub mod art;
pub mod cli;
pub mod exit;
pub mod geometry;
pub mod link;
pub mod log;
pub mod model;
pub mod protocol;
pub mod stack;
pub mod ui;

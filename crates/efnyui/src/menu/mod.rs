//! Menus as on macOS, for whatever they belong to: a menu bar's titles, or an
//! icon on the dock.
//!
//! Most of it is plain logic: what a menu's rows are ([`rows`]), where they go
//! ([`column`]), what the pointer and keys do to them ([`track`]), and how a
//! closed one goes ([`leave`]). A program has a [`host::Host`], which keeps
//! that going and does what is chosen, and one popup, [`view::MenuView`],
//! with the open menu and its flyouts in it.
//!
//! What choosing a row does is the program's own: a type of [`rows::Acts`].
pub mod column;
pub mod field;
pub mod head;
pub mod host;
pub mod leave;
pub mod listen;
mod row;
pub mod rows;
#[cfg(test)]
pub mod testing;
pub mod track;
pub mod view;

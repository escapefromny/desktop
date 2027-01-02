//! What EscapeFromNY's own programs share on the screen, so that it looks and
//! behaves the same in each: for now their menus ([`menu`]), and the
//! pictures those are made of, in the desktop's own colours ([`theme`]). And
//! a window's own buttons ([`buttons`]), a program's menus behind one button in its
//! title bar ([`app_menu`]), and what keeps a gpui program's memory
//! small ([`thrift`]).
pub mod app_menu;
pub mod art;
pub mod assets;
pub mod buttons;
pub mod geometry;
pub mod keys;
pub mod menu;
pub mod style;
pub mod theme;
pub mod thrift;

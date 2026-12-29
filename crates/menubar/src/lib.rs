//! EscapeFromNY's menu bar as its own process. snake (the menu daemon) says
//! what the menus are; this draws them and tracks the pointer and keyboard.
//!
//! Only `ui` knows gpui. The rest is plain logic: what a menu's rows are
//! (`rows`), where they go (`column`), what the pointer and keys do to them
//! (`track`), and whose menus to show (`focus`).
pub mod bluetooth;
pub mod bus;
pub mod calendar;
pub mod clock;
pub mod column;
pub mod demo;
pub mod field;
pub mod focus;
pub mod geometry;
pub mod head;
pub mod host;
pub mod keys;
pub mod leave;
pub mod log;
pub mod logo;
pub mod net;
pub mod nudge;
pub mod power;
pub mod prefs;
pub mod props;
pub mod queue;
pub mod rows;
pub mod run;
pub mod settings;
pub mod slider;
pub mod sound;
pub mod system;
pub mod thrift;
pub mod track;
pub mod tray;
pub mod ui;
pub mod wifi;
pub mod wire;

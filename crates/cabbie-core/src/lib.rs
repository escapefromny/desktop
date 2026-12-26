//! The cabbie remapping engine.
//!
//! This crate is pure: it turns input events plus context (focus, keyboard
//! type, features, settings, state) into output events, and owns roles, the
//! pipeline, actions, modifier suspend, key repeat and throttling. It never
//! touches devices, D-Bus or the filesystem. Time comes from an injected
//! [`Clock`], so every timing behavior is deterministic under test.
//!
//! - [`Engine`] is the pipeline. The daemon feeds it key events per device
//!   and writes the [`OutEvent`]s it returns to uinput, paced by
//!   [`pacing::schedule`]; it carries out [`Effect`]s.
//! - [`roles`] holds the role tables and keyboard-type resolution.
//! - [`context`] and [`env`] work out the context, groups, desktop and
//!   distro the `when` clauses test.
//! - [`probe`] is `cabbie test`: one combo (or a few) in a set-up context,
//!   with what fired and why.
//! - [`reverse`] is `DisplayChords`: the physical chord cabbie turns into
//!   a GTK accelerator.

mod clock;
pub mod context;
mod engine;
pub mod env;
mod output;
pub mod pacing;
pub mod probe;
pub mod reverse;
pub mod roles;
pub mod trace;

pub use clock::{Clock, ManualClock, SystemClock};
pub use engine::{
    DIAGNOSTICS_COMBO, DeviceId, DeviceInfo, EMERGENCY_HOLD, Engine, PointerActivity, StateError,
    multitap_action,
};
pub use output::{Effect, KeyValue, OutEvent, Output, Source};

//! cabbie's session-bus control interface.
//!
//! This crate owns the `com.escapefromny.cabbie1` interface: `SetFocus`,
//! `SetScreenFocus`, `SetEnabled`, `SetFeature`, `SetSetting`, `Status` and
//! the `StatusChanged` signal, exactly as `dbus-contract.md` gives them,
//! and `DisplayChords(app_id s, wm_class s, accels as) -> as`, which
//! answers from the configuration which physical chord makes each GTK
//! accelerator. It validates bus calls and hands them to the engine
//! through [`Control`], and never carries key events in either direction. zbus is used only
//! through its blocking API, on its default async-io executor; no Tokio.
//!
//! It also owns the daemon's runtime state: the feature and setting
//! toggles kept in `runtime.toml` ([`runtime`]), and the [`Status`]
//! snapshot that `Status()` and the diagnostics report ([`status`]), the
//! desktop notifications cabbie sends ([`notifications`]), and config hot
//! reload ([`reload`]).

mod control;
mod error;
pub mod notifications;
pub mod reload;
pub mod runtime;
mod service;
pub mod status;

pub use control::Control;
pub use error::{MethodError, StartError};
pub use service::{Log, ServiceHandle, serve, serve_session};
pub use status::{DeviceClass, DeviceStatus, EngineStatus, Status};

/// Well-known bus name cabbie owns on the session bus.
pub const BUS_NAME: &str = "com.escapefromny.cabbie";

/// Object path the interface is served at.
pub const OBJECT_PATH: &str = "/com/escapefromny/cabbie";

/// Interface name.
pub const INTERFACE: &str = "com.escapefromny.cabbie1";

#[cfg(test)]
mod tests {
    use super::*;

    /// D-Bus spec: two or more dot-separated elements of `[A-Za-z0-9_-]`
    /// (interfaces: `[A-Za-z0-9_]`), none empty or starting with a digit,
    /// at most 255 bytes.
    fn is_valid_dotted_name(name: &str, allow_hyphen: bool) -> bool {
        let elements: Vec<&str> = name.split('.').collect();
        name.len() <= 255
            && elements.len() >= 2
            && elements.iter().all(|e| {
                !e.is_empty()
                    && !e.starts_with(|c: char| c.is_ascii_digit())
                    && e.chars().all(|c| {
                        c.is_ascii_alphanumeric() || c == '_' || (allow_hyphen && c == '-')
                    })
            })
    }

    /// D-Bus spec: `/`, or `/`-separated non-empty elements of `[A-Za-z0-9_]`
    /// with no trailing slash.
    fn is_valid_object_path(path: &str) -> bool {
        path == "/"
            || path.strip_prefix('/').is_some_and(|rest| {
                rest.split('/').all(|e| {
                    !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                })
            })
    }

    #[test]
    fn names_are_valid_dbus_names() {
        assert!(is_valid_dotted_name(BUS_NAME, true));
        assert!(is_valid_dotted_name(INTERFACE, false));
        assert!(is_valid_object_path(OBJECT_PATH));
    }

    #[test]
    fn object_path_mirrors_bus_name() {
        assert_eq!(OBJECT_PATH, format!("/{}", BUS_NAME.replace('.', "/")));
    }

    #[test]
    fn interface_is_versioned_bus_name() {
        assert_eq!(INTERFACE, format!("{BUS_NAME}1"));
    }

    #[test]
    fn validators_reject_bad_names() {
        assert!(!is_valid_dotted_name("cabbie", true));
        assert!(!is_valid_dotted_name("com..cabbie", true));
        assert!(!is_valid_dotted_name("com.1cabbie", true));
        assert!(!is_valid_dotted_name("com.escape-from", false));
        assert!(!is_valid_dotted_name(
            &format!("a.{}", "b".repeat(254)),
            true
        ));
        assert!(!is_valid_object_path(""));
        assert!(!is_valid_object_path("com/cabbie"));
        assert!(!is_valid_object_path("/com/cabbie/"));
        assert!(!is_valid_object_path("/com//cabbie"));
        assert!(!is_valid_object_path("/com/cab-bie"));
    }
}

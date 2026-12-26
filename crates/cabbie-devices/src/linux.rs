//! The Linux evdev/uinput backend.
//!
//! This module enumerates and watches `/dev/input`, grabs keyboards and
//! creates cabbie's uinput output devices. Nothing here may open a real
//! device under unit test: unit tests cover the pure parts (sysfs parsing
//! over a fake tree, the open guard, event translation, hotplug event
//! mapping). Device integration tests go through the [`device_test`] guard.

pub mod backend;
pub mod device_test;
pub mod drain;
#[cfg(test)]
pub(crate) mod fake_tree;
pub mod grab;
pub mod hotplug;
pub mod open;
pub mod reader;
pub mod sysfs;
pub mod translate;
pub mod uinput;

/// Directory holding the kernel's evdev nodes.
pub const INPUT_DIR: &str = "/dev/input";

/// Reports whether a file name in [`INPUT_DIR`] is an evdev event node
/// (`event` followed by one or more ASCII digits). Pure: it inspects the
/// name only and never touches the filesystem.
pub fn is_event_node(file_name: &str) -> bool {
    file_name
        .strip_prefix("event")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_event_nodes() {
        assert!(is_event_node("event0"));
        assert!(is_event_node("event17"));
        assert!(is_event_node("event007"));
    }

    #[test]
    fn rejects_other_input_nodes() {
        for name in ["mice", "mouse0", "js0", "by-id", "by-path", "uinput"] {
            assert!(!is_event_node(name), "{name}");
        }
    }

    #[test]
    fn rejects_malformed_names() {
        for name in [
            "", "event", "event-1", "event1a", "Event1", "xevent1", "event 1", "event١",
        ] {
            assert!(!is_event_node(name), "{name:?}");
        }
    }
}

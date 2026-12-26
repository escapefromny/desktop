//! Input device discovery and classification for cabbie.
//!
//! The classification half is pure: given what a device reports
//! (capabilities, bus, IDs, names, sysfs location) it decides whether the
//! device is a keyboard, pointer, virtual or ignored device, applies include
//! and exclude rules, and resolves the keyboard type.
//!
//! The Linux backend (the [`linux`] module) owns the evdev and uinput side:
//! reading device facts from sysfs, the guarded open and grab, device
//! threads, hotplug, and cabbie's output devices. The [`daemon`] module is
//! the loop that ties devices, engine, pacing and outputs together behind
//! traits, and [`serve`] wires the real parts into it for `cabbie serve`.
//! Unit tests never open a real input device: they use the traits, fakes
//! and a fake sysfs tree. Device integration tests (`tests/device.rs`) run
//! the real path in test mode.

pub mod classify;
pub mod daemon;
pub mod facts;
#[cfg(test)]
mod fixtures;
pub mod kbtype;
pub mod linux;
pub mod listing;
pub mod mode;
pub mod rules;
pub mod serve;

pub use classify::{Class, Classified, Handling, Reason, classify, keypad_excluded};
pub use facts::DeviceFacts;
pub use mode::{Mode, OUTPUT_KEYBOARD, OUTPUT_POINTER, TestPrefix};

/// The kernel's `BUS_VIRTUAL` bus type (`linux/input.h`).
pub const BUS_VIRTUAL: u16 = 0x06;

/// Prefix of a uinput device's devpath (its sysfs path relative to `/sys`):
/// RustDesk, ydotool and cabbie's own outputs live here.
pub const VIRTUAL_DEVPATH_PREFIX: &str = "/devices/virtual/input/";

/// Reports whether a device is virtual: its bus type is `BUS_VIRTUAL`, or its
/// devpath (sysfs path relative to `/sys`) lies under `/devices/virtual/input/`,
/// where uinput devices are. A uhid device (`/devices/virtual/misc/uhid/…`,
/// how BlueZ creates Bluetooth keyboards) reports its real bus, and is
/// virtual only if that bus is `BUS_VIRTUAL`.
pub fn is_virtual(bus_type: u16, devpath: &str) -> bool {
    bus_type == BUS_VIRTUAL || devpath.starts_with(VIRTUAL_DEVPATH_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUS_USB: u16 = 0x03;
    const BUS_BLUETOOTH: u16 = 0x05;
    const BUS_I8042: u16 = 0x11;
    const UHID: &str = "/devices/virtual/misc/uhid/0005:046D:B35B.0004/input/input10";

    #[test]
    fn virtual_bus_is_virtual_whatever_the_path() {
        assert!(is_virtual(
            BUS_VIRTUAL,
            "/devices/pci0000:00/usb1/input/input3"
        ));
        assert!(is_virtual(BUS_VIRTUAL, ""));
    }

    #[test]
    fn virtual_devpath_is_virtual_whatever_the_bus() {
        assert!(is_virtual(BUS_USB, "/devices/virtual/input/input9"));
    }

    #[test]
    fn a_uhid_device_is_virtual_only_on_the_virtual_bus() {
        assert!(!is_virtual(BUS_BLUETOOTH, UHID));
        assert!(!is_virtual(BUS_USB, UHID));
        assert!(is_virtual(BUS_VIRTUAL, UHID));
    }

    #[test]
    fn only_the_uinput_part_of_devices_virtual_counts() {
        assert!(!is_virtual(
            BUS_USB,
            "/devices/virtual/misc/foo/input/input3"
        ));
        assert!(!is_virtual(BUS_USB, "/devices/virtual/input"));
        assert!(!is_virtual(BUS_USB, "/devices/virtual/inputs/input3"));
        assert!(is_virtual(BUS_USB, "/devices/virtual/input/input3"));
    }

    #[test]
    fn physical_devices_are_not_virtual() {
        assert!(!is_virtual(
            BUS_USB,
            "/devices/pci0000:00/usb1/1-1/input/input3"
        ));
        assert!(!is_virtual(
            BUS_I8042,
            "/devices/platform/i8042/serio0/input/input0"
        ));
        assert!(!is_virtual(BUS_USB, ""));
    }

    #[test]
    fn devpath_must_start_with_the_virtual_prefix() {
        assert!(!is_virtual(
            BUS_USB,
            "/devices/pci0000:00/devices/virtual/x"
        ));
        assert!(!is_virtual(BUS_USB, "/devices/virtualish/input/input1"));
        assert!(!is_virtual(BUS_USB, "devices/virtual/input/input1"));
    }
}

//! Source devices for device tests: `cabbie-test*` keyboards, combo
//! receivers and mice made through uinput, which the tests type on.
//! Each is destroyed on drop, which unplugs it the way the kernel unplugs
//! a USB device: its evdev node goes away and every fd open on it, grabbed
//! or not, wakes with `POLLERR | POLLHUP` and reads `ENODEV`.

use cabbie_devices::linux::open::open;
use cabbie_devices::linux::sysfs::{self, Roots};
use cabbie_devices::{Mode, TestPrefix};
use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, BusType, InputEvent, InputId, KeyCode, MiscCode, RelativeAxisCode};

use crate::support::{BTN_LEFT, EV_KEY, EV_MSC, MSC_SCAN, eventually};

/// The bus, vendor, product and version of [`SourceDevice::usb_keyboard`]:
/// made up, and the same every time, as a real keyboard's are.
pub const USB_ID: (u16, u16, u16, u16) = (0x03, 0x1209, 0xcab1, 0x0111);

/// A source device the test types on. Destroyed on drop.
pub struct SourceDevice {
    dev: VirtualDevice,
    pub event: String,
    pub name: String,
}

impl SourceDevice {
    fn build(name: String, keys: &[u16], rel: &[u16], scan: bool) -> SourceDevice {
        Self::build_as(name, None, keys, rel, scan)
    }

    fn build_as(
        name: String,
        id: Option<InputId>,
        keys: &[u16],
        rel: &[u16],
        scan: bool,
    ) -> SourceDevice {
        let mut key_set = AttributeSet::<KeyCode>::new();
        for &k in keys {
            key_set.insert(KeyCode::new(k));
        }
        let mut b = VirtualDevice::builder()
            .unwrap()
            .name(&name)
            .with_keys(&key_set)
            .unwrap();
        if let Some(id) = id {
            b = b.input_id(id);
        }
        let mut rel_set = AttributeSet::<RelativeAxisCode>::new();
        if !rel.is_empty() {
            for &r in rel {
                rel_set.insert(RelativeAxisCode(r));
            }
            b = b.with_relative_axes(&rel_set).unwrap();
        }
        let mut msc_set = AttributeSet::<MiscCode>::new();
        if scan {
            msc_set.insert(MiscCode::MSC_SCAN);
            b = b.with_msc(&msc_set).unwrap();
        }
        let mut dev = b.build().unwrap();
        let mut event = None;
        assert!(eventually(|| {
            event = dev
                .enumerate_dev_nodes_blocking()
                .ok()
                .and_then(|mut nodes| nodes.next())
                .and_then(|n| n.ok())
                .and_then(|p| sysfs::event_name(&p).map(str::to_owned));
            event.is_some()
        }));
        let event = event.unwrap();
        // udev sets the node's group a moment after it appears; wait until
        // it can be opened, so cabbie's start never races the permission.
        let mode = Mode::Test(TestPrefix::new(&name).unwrap());
        assert!(
            eventually(|| open(&Roots::default(), &event, &mode, false).is_ok()),
            "{name} never became readable"
        );
        SourceDevice { dev, event, name }
    }

    /// A keyboard: every code from ESC to F24 (1..=194).
    pub fn keyboard(prefix: &TestPrefix, what: &str) -> SourceDevice {
        let keys: Vec<u16> = (1..=194).collect();
        Self::build(format!("{} {what}", prefix.as_str()), &keys, &[], false)
    }

    /// A keyboard on USB with a fixed [`USB_ID`]: unplugged and plugged in
    /// again, it comes back with the same name and ID, as a real one does.
    pub fn usb_keyboard(prefix: &TestPrefix, what: &str) -> SourceDevice {
        let keys: Vec<u16> = (1..=194).collect();
        let (bus, vendor, product, version) = USB_ID;
        let id = InputId::new(BusType(bus), vendor, product, version);
        let name = format!("{} {what}", prefix.as_str());
        Self::build_as(name, Some(id), &keys, &[], false)
    }

    /// A keyboard that also sends scan codes (`MSC_SCAN`), as real ones
    /// do; see [`SourceDevice::scanned`].
    pub fn scanning_keyboard(prefix: &TestPrefix, what: &str) -> SourceDevice {
        let keys: Vec<u16> = (1..=194).collect();
        Self::build(format!("{} {what}", prefix.as_str()), &keys, &[], true)
    }

    /// A combo receiver: a keyboard with mouse buttons and axes.
    pub fn combo(prefix: &TestPrefix) -> SourceDevice {
        let mut keys: Vec<u16> = (1..=194).collect();
        keys.extend([BTN_LEFT, BTN_LEFT + 1]);
        Self::build(
            format!("{} combo", prefix.as_str()),
            &keys,
            &[0, 1, 8],
            false,
        )
    }

    /// A mouse.
    pub fn mouse(prefix: &TestPrefix) -> SourceDevice {
        Self::build(
            format!("{} mouse", prefix.as_str()),
            &[BTN_LEFT, BTN_LEFT + 1],
            &[0, 1],
            false,
        )
    }

    /// Writes events and a `SYN_REPORT`.
    pub fn emit(&mut self, events: &[(u16, u16, i32)]) {
        let events: Vec<InputEvent> = events
            .iter()
            .map(|&(t, c, v)| InputEvent::new(t, c, v))
            .collect();
        self.dev.emit(&events).unwrap();
    }

    pub fn key(&mut self, code: u16, value: i32) {
        self.emit(&[(EV_KEY, code, value)]);
    }

    /// A key event in one frame with its scan code before it, as a real
    /// keyboard reports it (the scan code is made up from the key code).
    pub fn scanned(&mut self, code: u16, value: i32) {
        let scan = 0x70000 + i32::from(code);
        self.emit(&[(EV_MSC, MSC_SCAN, scan), (EV_KEY, code, value)]);
    }
}

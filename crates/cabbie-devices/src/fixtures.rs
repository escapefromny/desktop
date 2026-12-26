//! Device fixtures for the classification tests (keys.md, Test plan
//! "Devices"): a physical keyboard, the Keychron in both modes, a combo
//! receiver, RustDesk's uinput device, ydotool, cabbie's own devices, a
//! mouse, a touchpad, a keyboard with a touchpad on its own node and a
//! power button. Each is what the device reports through sysfs, written
//! out by hand. The config helpers are in `config`.

mod config;

pub use config::*;

use crate::facts::*;

const BUS_USB: u16 = 0x03;
const BUS_HOST: u16 = 0x19;
const BUS_I8042: u16 = 0x11;
const BUS_BLUETOOTH: u16 = 0x05;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const KEY_POWER: u16 = 116;

/// The keys of a full-size keyboard: every code from ESC (1) to F12 (88)
/// and the navigation block, enough to pass the keyboard test.
fn keyboard_keys() -> Bits<12> {
    let mut k = Bits::default();
    for code in 1..=88 {
        k.set(code);
    }
    for code in 96..=127 {
        k.set(code);
    }
    k
}

/// A keyboard with Num Lock, Caps Lock and Scroll Lock LEDs.
fn keyboard_caps() -> Caps {
    Caps {
        ev: Bits::of(&[0, EV_KEY, EV_MSC, EV_LED, 0x14]),
        key: keyboard_keys(),
        led: Bits::of(&[LED_NUML, LED_CAPSL, 2]),
        ..Caps::default()
    }
}

fn mouse_caps() -> Caps {
    Caps {
        ev: Bits::of(&[0, EV_KEY, EV_REL, EV_MSC]),
        key: Bits::of(&[BTN_LEFT, BTN_RIGHT, 0x112]),
        rel: Bits::of(&[REL_X, REL_Y, REL_WHEEL]),
        ..Caps::default()
    }
}

fn base(event: u32, name: &str, devpath: &str) -> DeviceFacts {
    DeviceFacts {
        node: format!("/dev/input/event{event}"),
        name: name.into(),
        devpath: devpath.into(),
        ..DeviceFacts::default()
    }
}

/// A laptop's built-in keyboard.
pub fn laptop_keyboard() -> DeviceFacts {
    DeviceFacts {
        phys: "isa0060/serio0/input0".into(),
        bus: BUS_I8042,
        vendor: 0x0001,
        product: 0x0001,
        version: 0xab41,
        caps: keyboard_caps(),
        ..base(
            3,
            "AT Translated Set 2 keyboard",
            "/devices/platform/i8042/serio0/input/input3",
        )
    }
}

/// An external Apple keyboard: a Caps Lock LED, and no Num Lock LED.
pub fn magic_keyboard() -> DeviceFacts {
    DeviceFacts {
        by_id: vec!["/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd".into()],
        phys: "usb-0000:00:14.0-1/input0".into(),
        uniq: "F0B3EC0AA1B2".into(),
        bus: BUS_USB,
        vendor: 0x05ac,
        product: 0x029c,
        version: 0x0111,
        caps: Caps {
            led: Bits::of(&[LED_CAPSL]),
            ..keyboard_caps()
        },
        ..base(
            4,
            "Apple Inc. Magic Keyboard",
            "/devices/pci0000:00/0000:00:14.0/usb1/1-1/1-1:1.0/input/input4",
        )
    }
}

/// The Keychron K3 in wireless mode, over classic Bluetooth. BlueZ's
/// `UserspaceHID` (on by default) creates it through uhid, so its devpath
/// is under `/devices/virtual/misc/uhid/` while its bus is Bluetooth. Its
/// Mac/Windows switch changes which codes the modifier keys send, not the
/// name, so both modes look alike apart from the product ID; neither needs
/// an override under `label`.
pub fn keychron(mac_mode: bool) -> DeviceFacts {
    let product = if mac_mode { 0x024f } else { 0x0250 };
    let event = if mac_mode { 7 } else { 8 };
    DeviceFacts {
        phys: "dc:a6:32:00:00:01".into(),
        uniq: "dc:a6:32:00:00:02".into(),
        bus: BUS_BLUETOOTH,
        vendor: 0x05ac,
        product,
        version: 0x0001,
        caps: keyboard_caps(),
        ..base(
            event,
            "Keychron Keychron K3",
            &format!("/devices/virtual/misc/uhid/0005:05AC:{product:04X}.0001/input/input{event}"),
        )
    }
}

/// A USB receiver that presents its keyboard and mouse as one device.
pub fn combo_receiver() -> DeviceFacts {
    let mut caps = keyboard_caps();
    caps.ev.set(EV_REL);
    caps.key.set(BTN_LEFT);
    caps.key.set(BTN_RIGHT);
    caps.rel = Bits::of(&[REL_X, REL_Y, REL_WHEEL]);
    DeviceFacts {
        phys: "usb-0000:00:14.0-2/input0".into(),
        bus: BUS_USB,
        vendor: 0x1997,
        product: 0x2433,
        version: 0x0110,
        caps,
        ..base(
            9,
            "Wireless Combo Receiver",
            "/devices/pci0000:00/0000:00:14.0/usb1/1-2/1-2:1.0/input/input9",
        )
    }
}

/// A Bluetooth LE keyboard: BlueZ creates it through uhid, so its devpath
/// is under `/devices/virtual/misc/uhid/`, but its bus is Bluetooth: it is
/// a physical keyboard.
pub fn ble_keyboard() -> DeviceFacts {
    DeviceFacts {
        bus: BUS_BLUETOOTH,
        vendor: 0x046d,
        product: 0xb35b,
        caps: keyboard_caps(),
        ..base(
            10,
            "MX Keys Mac Keyboard",
            "/devices/virtual/misc/uhid/0005:046D:B35B.0004/input/input10",
        )
    }
}

/// RustDesk's uinput keyboard. Like the real one on the target host, it
/// claims bus USB; only its `/devices/virtual/input/` path makes it virtual.
pub fn rustdesk() -> DeviceFacts {
    DeviceFacts {
        bus: BUS_USB,
        caps: keyboard_caps(),
        ..base(
            20,
            "RustDesk UInput Keyboard",
            "/devices/virtual/input/input20",
        )
    }
}

/// ydotool's daemon device: claims bus USB, but lives under
/// `/devices/virtual/`, with keys and relative axes.
pub fn ydotool() -> DeviceFacts {
    let mut caps = keyboard_caps();
    caps.ev.set(EV_REL);
    caps.rel = Bits::of(&[REL_X, REL_Y, REL_WHEEL]);
    DeviceFacts {
        bus: BUS_USB,
        vendor: 0x2333,
        product: 0x6666,
        caps,
        ..base(
            21,
            "ydotoold virtual device",
            "/devices/virtual/input/input21",
        )
    }
}

/// cabbie's output keyboard (`name` lets tests use the test-mode name).
pub fn cabbie_keyboard(name: &str) -> DeviceFacts {
    DeviceFacts {
        bus: crate::BUS_VIRTUAL,
        caps: keyboard_caps(),
        ..base(30, name, "/devices/virtual/input/input30")
    }
}

/// cabbie's output pointer.
pub fn cabbie_pointer(name: &str) -> DeviceFacts {
    DeviceFacts {
        bus: crate::BUS_VIRTUAL,
        caps: mouse_caps(),
        ..base(31, name, "/devices/virtual/input/input31")
    }
}

/// A USB mouse.
pub fn mouse() -> DeviceFacts {
    DeviceFacts {
        phys: "usb-0000:00:14.0-3/input0".into(),
        bus: BUS_USB,
        vendor: 0x046d,
        product: 0xc077,
        version: 0x0111,
        caps: mouse_caps(),
        ..base(
            5,
            "Logitech USB Optical Mouse",
            "/devices/pci0000:00/0000:00:14.0/usb1/1-3/1-3:1.0/input/input5",
        )
    }
}

/// A laptop touchpad: multitouch axes, no EV_REL.
pub fn touchpad() -> DeviceFacts {
    DeviceFacts {
        bus: BUS_I8042,
        vendor: 0x0002,
        product: 0x0007,
        caps: Caps {
            ev: Bits::of(&[0, EV_KEY, EV_ABS]),
            key: Bits::of(&[BTN_LEFT, BTN_TOUCH]),
            abs: Bits::of(&[ABS_X, 1, ABS_MT_POSITION_X, 0x36]),
            ..Caps::default()
        },
        ..base(
            6,
            "SynPS/2 Synaptics TouchPad",
            "/devices/platform/i8042/serio1/input/input6",
        )
    }
}

/// A keyboard whose touchpad reports on the keyboard's own node: touch
/// axes and `BTN_TOUCH`, no EV_REL.
pub fn touch_keyboard() -> DeviceFacts {
    let mut kb = combo_receiver();
    kb.name = "Touch Keyboard".into();
    kb.caps.ev = Bits::of(&[0, EV_KEY, EV_ABS, EV_MSC, EV_LED]);
    kb.caps.rel = Bits::default();
    kb.caps.key.set(BTN_TOUCH);
    kb.caps.abs = Bits::of(&[ABS_X, 1, ABS_MT_POSITION_X, 0x36]);
    kb
}

/// The ACPI power button: EV_KEY with only KEY_POWER.
pub fn power_button() -> DeviceFacts {
    DeviceFacts {
        phys: "LNXPWRBN/button/input0".into(),
        bus: BUS_HOST,
        caps: Caps {
            ev: Bits::of(&[0, EV_KEY]),
            key: Bits::of(&[KEY_POWER]),
            ..Caps::default()
        },
        ..base(
            2,
            "Power Button",
            "/devices/LNXSYSTM:00/LNXPWRBN:00/input/input2",
        )
    }
}

/// A mouse with a devpath of its own, for trees holding several.
pub fn mouse_at(event: &str) -> DeviceFacts {
    DeviceFacts {
        devpath: format!("/devices/test/{event}/input/input-{event}"),
        node: format!("/dev/input/{event}"),
        ..mouse()
    }
}

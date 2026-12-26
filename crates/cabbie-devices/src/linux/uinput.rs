//! cabbie's uinput outputs: the keyboard the engine writes to, and the
//! pointer that carries grabbed combo receivers' pointer events.
//!
//! [`Outputs`] remembers every key and pointer button it has pressed and
//! releases them all on [`Sink::release_all`] and on drop, so a panic that
//! unwinds through the daemon still lifts every key and button.

use std::io;

use cabbie_config::Key;
use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, BusType, InputEvent, InputId, KeyCode, RelativeAxisCode};

use crate::daemon::{FRAME_CAPACITY, RawEvent, Sink};
use crate::facts::{Bits, EV_KEY, EV_REL};
use crate::mode::Mode;

/// The pointer's buttons: `BTN_LEFT` to `BTN_TASK`.
pub const POINTER_BUTTONS: std::ops::RangeInclusive<u16> = 0x110..=0x117;

/// The pointer's axes: X, Y, horizontal wheel, wheel and the two
/// high-resolution wheels.
pub const POINTER_AXES: [u16; 6] = [0x00, 0x01, 0x06, 0x08, 0x0b, 0x0c];

/// The keyboard and pointer outputs.
#[derive(Debug)]
pub struct Outputs {
    keyboard: VirtualDevice,
    pointer: VirtualDevice,
    pressed: Bits<12>,
    /// Buttons pressed on the pointer and not released.
    buttons: Bits<12>,
    /// Reused for every forwarded frame, so forwarding does not allocate.
    frame: Vec<InputEvent>,
}

fn id() -> InputId {
    InputId::new(BusType::BUS_VIRTUAL, 0, 0, 1)
}

impl Outputs {
    /// Creates both devices, named for `mode`. Fails with
    /// `PermissionDenied` when `/dev/uinput` is not writable.
    pub fn create(mode: &Mode) -> io::Result<Outputs> {
        let mut keys = AttributeSet::<KeyCode>::new();
        for key in Key::all() {
            keys.insert(KeyCode::new(key.code()));
        }
        let kb_name = mode.output_keyboard();
        let keyboard = VirtualDevice::builder()?
            .name(&kb_name)
            .input_id(id())
            .with_keys(&keys)?
            .build()?;
        let mut buttons = AttributeSet::<KeyCode>::new();
        for code in POINTER_BUTTONS {
            buttons.insert(KeyCode::new(code));
        }
        let mut axes = AttributeSet::<RelativeAxisCode>::new();
        for code in POINTER_AXES {
            axes.insert(RelativeAxisCode(code));
        }
        let ptr_name = mode.output_pointer();
        let pointer = VirtualDevice::builder()?
            .name(&ptr_name)
            .input_id(id())
            .with_keys(&buttons)?
            .with_relative_axes(&axes)?
            .build()?;
        Ok(Outputs {
            keyboard,
            pointer,
            pressed: Bits::default(),
            buttons: Bits::default(),
            frame: Vec::with_capacity(FRAME_CAPACITY),
        })
    }
}

impl Sink for Outputs {
    fn key(&mut self, code: u16, value: i32) -> io::Result<()> {
        self.keyboard
            .emit(&[InputEvent::new(EV_KEY, code, value)])?;
        track(&mut self.pressed, code, value);
        Ok(())
    }

    fn pointer(&mut self, events: &[RawEvent]) -> io::Result<()> {
        self.frame.clear();
        self.frame.extend(
            events
                .iter()
                .filter(|e| e.kind == EV_KEY || e.kind == EV_REL)
                .map(|e| InputEvent::new(e.kind, e.code, e.value)),
        );
        if self.frame.is_empty() {
            return Ok(());
        }
        self.pointer.emit(&self.frame)?;
        for e in &self.frame {
            if e.event_type().0 == EV_KEY {
                track(&mut self.buttons, e.code(), e.value());
            }
        }
        Ok(())
    }

    fn release_all(&mut self) -> io::Result<()> {
        let mut result = self.release_buttons();
        for code in self.pressed.iter().collect::<Vec<_>>() {
            if let Err(e) = self.key(code, 0) {
                result = Err(e);
            }
        }
        self.pressed = Bits::default();
        result
    }
}

impl Outputs {
    /// Releases every button this sink has pressed and not released.
    fn release_buttons(&mut self) -> io::Result<()> {
        let releases: Vec<InputEvent> = self
            .buttons
            .iter()
            .map(|code| InputEvent::new(EV_KEY, code, 0))
            .collect();
        self.buttons = Bits::default();
        if releases.is_empty() {
            return Ok(());
        }
        self.pointer.emit(&releases)
    }
}

/// Follows one key or button event in `held`.
fn track(held: &mut Bits<12>, code: u16, value: i32) {
    match value {
        0 => held.clear(code),
        1 => held.set(code),
        _ => {}
    }
}

impl Drop for Outputs {
    fn drop(&mut self) {
        if let Err(e) = self.release_all() {
            log::warn!("releasing held keys on exit failed: {e}");
        }
    }
}

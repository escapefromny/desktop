//! Turning a device's raw events into what the daemon needs. Pure: the
//! reader thread feeds it every event it reads.
//!
//! - A grabbed keyboard's keys go to the engine one by one. Its pointer
//!   events (`EV_REL` and `BTN_*` buttons), if it is a combo receiver, are
//!   collected per `SYN_REPORT` frame and forwarded unchanged on cabbie's
//!   pointer; a keyboard that is not a combo receiver drops them. A frame
//!   longer than [`Frame`] holds goes out in pieces.
//! - A watched pointer reports activity once per frame that has motion,
//!   touch or a button (`EV_REL`, `EV_ABS`, `BTN_*`; never a key),
//!   at most once per [`ACTIVITY_INTERVAL`] for motion, but always for a
//!   frame with a physical button press or the wheel, so a click or a
//!   scroll is never rate-limited away. The report says which of the two
//!   it was ([`activity_of`]): a physical button press or the wheel
//!   decides an undecided tap-and-hold key; motion, touch contact
//!   included, does not (keys.md, Pointer awareness).

use std::time::{Duration, Instant};

use cabbie_core::{DeviceId, PointerActivity};

use crate::daemon::{DeviceMsg, Frame, RawEvent};
use crate::facts::{EV_ABS, EV_KEY, EV_REL};

/// `EV_SYN`.
pub const EV_SYN: u16 = 0x00;
/// `SYN_REPORT`.
pub const SYN_REPORT: u16 = 0;
/// `SYN_DROPPED`.
pub const SYN_DROPPED: u16 = 3;

/// The most often a watched pointer's motion is reported.
pub const ACTIVITY_INTERVAL: Duration = Duration::from_millis(5);

/// Button codes: `BTN_MISC` (0x100) to just below `KEY_OK` (0x160), and
/// `BTN_TRIGGER_HAPPY` (0x2c0) up.
pub fn is_button(code: u16) -> bool {
    (0x100..0x160).contains(&code) || code >= 0x2c0
}

/// `REL_HWHEEL`, `REL_WHEEL`, `REL_WHEEL_HI_RES`, `REL_HWHEEL_HI_RES`.
const WHEEL_AXES: [u16; 4] = [0x06, 0x08, 0x0b, 0x0c];

/// Touch and tool-proximity codes in the `BTN_DIGI` block: `BTN_TOOL_PEN`
/// (0x140) to `BTN_TOOL_QUINTTAP` (0x148), `BTN_TOUCH` (0x14a) and
/// `BTN_TOOL_DOUBLETAP` (0x14d) to `BTN_TOOL_QUADTAP` (0x14f). They say a
/// finger, pen or puck touches or nears the surface, not that anything was
/// pressed. The stylus buttons between them (`BTN_STYLUS3` 0x149,
/// `BTN_STYLUS` 0x14b, `BTN_STYLUS2` 0x14c) are physical buttons.
pub fn is_touch_contact(code: u16) -> bool {
    (0x140..=0x148).contains(&code) || code == 0x14a || (0x14d..=0x14f).contains(&code)
}

/// Whether `ev` is a physical button press or a wheel step: activity that
/// is about to click or scroll, not just move. Physical buttons are every
/// [`is_button`] code but touch contact ([`is_touch_contact`]): misc
/// `BTN_0`..`BTN_9`, mouse `BTN_LEFT`..`BTN_TASK`, joystick and gamepad
/// buttons, stylus buttons, `BTN_GEAR_*` and `BTN_TRIGGER_HAPPY*`. Touch
/// contact is motion (owner ruling, R-R3-AB-1): a finger landing for a new
/// touchpad stroke, or a palm, must not turn a CapsLock tap into Ctrl.
fn is_button_class(ev: RawEvent) -> bool {
    (ev.kind == EV_KEY && is_button(ev.code) && !is_touch_contact(ev.code) && ev.value == 1)
        || (ev.kind == EV_REL && WHEEL_AXES.contains(&ev.code))
}

/// What kind of pointer activity `events` (one frame) are: a physical
/// button press or the wheel in it makes it [`PointerActivity::Button`],
/// anything else (touch contact too) [`PointerActivity::Motion`].
pub fn activity_of(events: &[RawEvent]) -> PointerActivity {
    if events.iter().any(|&ev| is_button_class(ev)) {
        PointerActivity::Button
    } else {
        PointerActivity::Motion
    }
}

/// How the reader treats its device.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Keyboard { forward_pointer: bool },
    Pointer,
}

/// Per-device translation state.
#[derive(Debug)]
pub struct Translator {
    dev: DeviceId,
    kind: Kind,
    frame: Frame,
    active: bool,
    /// The frame has a physical button press or a wheel step.
    button: bool,
    last_activity: Option<Instant>,
}

impl Translator {
    pub fn new(dev: DeviceId, kind: Kind) -> Self {
        Translator {
            dev,
            kind,
            frame: Frame::new(),
            active: false,
            button: false,
            last_activity: None,
        }
    }

    /// Feeds one event read at `now`, appending messages for the daemon to
    /// `out`.
    pub fn feed(&mut self, ev: RawEvent, now: Instant, out: &mut Vec<DeviceMsg>) {
        let dev = self.dev;
        if ev.kind == EV_SYN {
            match ev.code {
                SYN_REPORT => self.end_frame(now, out),
                SYN_DROPPED => self.drop_frame(),
                _ => {}
            }
            return;
        }
        match self.kind {
            Kind::Keyboard { forward_pointer } => {
                let pointer = ev.kind == EV_REL || (ev.kind == EV_KEY && is_button(ev.code));
                if pointer {
                    if forward_pointer && !self.frame.push(ev) {
                        out.push(DeviceMsg::Pointer {
                            dev,
                            frame: self.frame,
                        });
                        self.frame.clear();
                        self.frame.push(ev);
                    }
                } else if ev.kind == EV_KEY {
                    out.push(DeviceMsg::Key {
                        dev,
                        code: ev.code,
                        value: ev.value,
                    });
                }
            }
            Kind::Pointer => {
                // Motion, touch and buttons; never a key, since a keyboard
                // with a touchpad on its node is watched too, and typing
                // on it is not pointer activity.
                let button = ev.kind == EV_KEY && is_button(ev.code);
                if matches!(ev.kind, EV_REL | EV_ABS) || button {
                    self.active = true;
                    self.button |= is_button_class(ev);
                }
            }
        }
    }

    fn end_frame(&mut self, now: Instant, out: &mut Vec<DeviceMsg>) {
        let dev = self.dev;
        if !self.frame.is_empty() {
            out.push(DeviceMsg::Pointer {
                dev,
                frame: self.frame,
            });
            self.frame.clear();
        }
        if self.active {
            let due = self
                .last_activity
                .is_none_or(|t| now.saturating_duration_since(t) >= ACTIVITY_INTERVAL);
            if self.button || due {
                let kind = if self.button {
                    PointerActivity::Button
                } else {
                    PointerActivity::Motion
                };
                out.push(DeviceMsg::Activity { dev, kind });
                self.last_activity = Some(now);
            }
        }
        self.active = false;
        self.button = false;
    }

    /// `SYN_DROPPED`: the kernel lost events; forget the partial frame.
    fn drop_frame(&mut self) {
        self.frame.clear();
        self.active = false;
        self.button = false;
    }
}

#[cfg(test)]
mod activity_tests;
#[cfg(test)]
mod tests;

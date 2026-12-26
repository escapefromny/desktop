//! A device thread ([`Reader`]) run on its own, without the daemon, and
//! what it reports: the key events it would hand to the engine, its
//! deferred grab, and how it ended.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use cabbie_core::DeviceId;
use cabbie_devices::daemon::{DeviceMsg, Notify};
use cabbie_devices::linux::reader::{Reader, Start};
use cabbie_devices::linux::translate::Kind;
use evdev::Device;

use crate::support::TIMEOUT;

/// A running reader, and what it reports.
pub struct Reported {
    _reader: Reader,
    keys: Receiver<(u16, i32)>,
    grabs: Receiver<u64>,
    ends: Receiver<DeviceMsg>,
}

impl Reported {
    /// Starts a keyboard's reader on `device`, which is open and grabbed
    /// as `start` says.
    pub fn spawn(device: Device, start: Start) -> Reported {
        let (keys_tx, keys) = mpsc::channel();
        let (grabs_tx, grabs) = mpsc::channel();
        let (ends_tx, ends) = mpsc::channel();
        let notify: Notify = Arc::new(move |msg| {
            match msg {
                DeviceMsg::Key { code, value, .. } => {
                    let _ = keys_tx.send((code, value));
                }
                DeviceMsg::Grabbed { serial, .. } => {
                    let _ = grabs_tx.send(serial);
                }
                DeviceMsg::Unplugged { .. } | DeviceMsg::Gone { .. } => {
                    let _ = ends_tx.send(msg);
                }
                // A failed grab shows as a timeout.
                _ => {}
            }
            true
        });
        let kind = Kind::Keyboard {
            forward_pointer: false,
        };
        let reader = Reader::spawn(device, DeviceId(1), kind, start, notify).unwrap();
        Reported {
            _reader: reader,
            keys,
            grabs,
            ends,
        }
    }

    /// Waits for the reader's deferred grab; returns its serial.
    pub fn grabbed(&self) -> u64 {
        self.grabs.recv_timeout(TIMEOUT).expect("no grab reported")
    }

    /// Waits for the reader to report that its device ended
    /// ([`DeviceMsg::Unplugged`] or [`DeviceMsg::Gone`]), and checks that
    /// it reports nothing more after that.
    pub fn ended(&self) -> DeviceMsg {
        let end = self.ends.recv_timeout(TIMEOUT).expect("no end reported");
        let more = self.ends.recv_timeout(Duration::from_millis(100));
        assert!(more.is_err(), "reported {end:?}, then {more:?}");
        end
    }

    /// Waits until the reader has reported the press of `code`, and
    /// returns every key event it reported up to then.
    pub fn until_press(&self, code: u16) -> Vec<(u16, i32)> {
        self.until((code, 1))
    }

    /// Waits until the reader has reported the release of `code`, and
    /// returns every key event it reported up to then.
    pub fn until_release(&self, code: u16) -> Vec<(u16, i32)> {
        self.until((code, 0))
    }

    fn until(&self, want: (u16, i32)) -> Vec<(u16, i32)> {
        let mut got = Vec::new();
        while !got.contains(&want) {
            match self.keys.recv_timeout(TIMEOUT) {
                Ok(k) => got.push(k),
                Err(_) => panic!("never reported {want:?}; got {got:?}"),
            }
        }
        // Anything reported late would come within a moment.
        while let Ok(k) = self.keys.recv_timeout(Duration::from_millis(100)) {
            got.push(k);
        }
        got
    }
}

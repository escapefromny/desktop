//! The real [`Backend`]: sysfs for facts, [`open_device`] for the guarded
//! open and the grab, one [`Reader`] thread per open device.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;

use cabbie_core::DeviceId;
use evdev::Device;

use crate::daemon::{Backend, Leds, Notify, Opened};
use crate::facts::DeviceFacts;
use crate::linux::grab::{Attempt, Grabbing, try_grab};
use crate::linux::open::{OpenError, open};
use crate::linux::reader::{Reader, Start, leds};
use crate::linux::sysfs::{self, Roots};
use crate::linux::translate::Kind;
use crate::mode::Mode;

/// Devices on this machine (or under test roots).
pub struct LinuxBackend {
    roots: Roots,
    udev_data: PathBuf,
    mode: Mode,
    notify: Notify,
    readers: HashMap<DeviceId, Reader>,
    /// The last [`Opened::Held`] serial handed out.
    serial: u64,
}

impl std::fmt::Debug for LinuxBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinuxBackend")
            .field("roots", &self.roots)
            .field("udev_data", &self.udev_data)
            .field("mode", &self.mode)
            .field("readers", &self.readers.len())
            .finish()
    }
}

impl LinuxBackend {
    pub fn new(roots: Roots, mode: Mode, notify: Notify) -> Self {
        LinuxBackend {
            roots,
            udev_data: PathBuf::from(sysfs::UDEV_DATA),
            mode,
            notify,
            readers: HashMap::new(),
            serial: 0,
        }
    }
}

/// Opens `event` without a grab, then [`start`]s it: everything
/// [`LinuxBackend::open`] does before it starts the device's reader.
/// `serial` is the last [`Opened::Held`] serial handed out.
pub fn open_device(
    roots: &Roots,
    event: &str,
    mode: &Mode,
    kind: Kind,
    serial: &mut u64,
) -> Result<(Device, Start, Opened), OpenError> {
    let mut device = open(roots, event, mode, false)?;
    let (start, opened) = start(&mut device, kind, serial)?;
    Ok((device, start, opened))
}

/// How a device just opened without a grab starts: a pointer is watched;
/// a keyboard is grabbed if nothing on it is down ([`crate::linux::grab`]),
/// or else held under the next `serial`.
///
/// The grab's own check flushes the key events queued since the open,
/// which the desktop has; nothing has read the device yet, so none is in
/// evdev's buffer ([`crate::linux::drain`]). Non-key events queued in those
/// microseconds (a combo receiver's motion, scan codes) are still read by
/// cabbie, so motion can reach the desktop twice, once.
pub fn start(device: &mut Device, kind: Kind, serial: &mut u64) -> io::Result<(Start, Opened)> {
    Ok(match kind {
        Kind::Pointer => (Start::Watch, Opened::Ready(None)),
        Kind::Keyboard { .. } => match try_grab(&mut Grabbing::new(device))? {
            Attempt::Grabbed => (Start::Grabbed, Opened::Ready(leds(device))),
            Attempt::Held => {
                *serial += 1;
                let serial = *serial;
                (Start::Held { serial }, Opened::Held { serial })
            }
        },
    })
}

impl Backend for LinuxBackend {
    fn list(&mut self) -> io::Result<Vec<String>> {
        sysfs::event_nodes(&self.roots)
    }

    fn facts(&mut self, event: &str) -> io::Result<DeviceFacts> {
        sysfs::read_facts(&self.roots, event)
    }

    /// Opens the device without a grab, then grabs a keyboard only if
    /// nothing on it is down ([`open_device`]).
    fn open(&mut self, event: &str, dev: DeviceId, kind: Kind) -> Result<Opened, OpenError> {
        let (device, start, opened) =
            open_device(&self.roots, event, &self.mode, kind, &mut self.serial)?;
        let reader =
            Reader::spawn(device, dev, kind, start, self.notify.clone()).map_err(OpenError::Io)?;
        self.readers.insert(dev, reader);
        Ok(opened)
    }

    fn close(&mut self, dev: DeviceId) {
        self.readers.remove(&dev);
    }

    fn set_leds(&mut self, dev: DeviceId, leds: Leds) {
        if let Some(r) = self.readers.get_mut(&dev) {
            r.set_leds(leds.numlock, leds.capslock);
        }
    }

    fn ready(&mut self, event: &str) -> bool {
        sysfs::udev_ready(&self.roots, &self.udev_data, event)
    }
}

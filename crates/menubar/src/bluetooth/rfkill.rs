//! The kernel's switch for radios. GNOME turns Bluetooth off with it, and it
//! is kept over a restart. On some computers the adapter is gone from the
//! system while it is off, and this is all that is left of it.
use std::io::Write;
use std::path::{Path, PathBuf};

/// The kernel's number for Bluetooth, and for "change all of a kind".
const BLUETOOTH: u8 = 2;
const CHANGE_ALL: u8 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    /// There is a Bluetooth radio.
    pub there: bool,
    /// Off by software.
    pub soft: bool,
    /// Off by a switch on the computer.
    pub hard: bool,
}

#[derive(Clone, Debug)]
pub struct Rfkill {
    /// Where radios are listed, and what to write changes to.
    pub list: PathBuf,
    pub device: PathBuf,
}

impl Default for Rfkill {
    fn default() -> Rfkill {
        Rfkill { list: "/sys/class/rfkill".into(), device: "/dev/rfkill".into() }
    }
}

impl Rfkill {
    pub fn state(&self) -> State {
        let read = |dir: &Path, name| std::fs::read_to_string(dir.join(name)).unwrap_or_default().trim().to_string();
        let radios = std::fs::read_dir(&self.list).into_iter().flatten().flatten().map(|e| e.path());
        radios.filter(|dir| read(dir, "type") == "bluetooth").fold(State::default(), |s, dir| State {
            there: true,
            soft: s.soft || read(&dir, "soft") == "1",
            hard: s.hard || read(&dir, "hard") == "1",
        })
    }

    /// Turns every Bluetooth radio on or off.
    pub fn set(&self, on: bool) -> std::io::Result<()> {
        // struct rfkill_event: a number, then kind, change, soft and hard.
        let mut event = [0; 8];
        (event[4], event[5], event[6]) = (BLUETOOTH, CHANGE_ALL, u8::from(!on));
        // In one write, as the kernel wants it.
        std::fs::OpenOptions::new().write(true).open(&self.device)?.write_all(&event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_bluetooth_radios() {
        let dir = tempfile::tempdir().unwrap();
        let radio = |name: &str, kind: &str, soft: &str, hard: &str| {
            let d = dir.path().join(name);
            std::fs::create_dir(&d).unwrap();
            for (file, text) in [("type", kind), ("soft", soft), ("hard", hard)] {
                std::fs::write(d.join(file), format!("{text}\n")).unwrap();
            }
        };
        let rfkill = Rfkill { list: dir.path().into(), device: dir.path().join("dev") };
        assert_eq!(rfkill.state(), State::default());
        radio("rfkill0", "wlan", "1", "1");
        assert_eq!(rfkill.state(), State::default());
        radio("rfkill1", "bluetooth", "0", "0");
        assert_eq!(rfkill.state(), State { there: true, soft: false, hard: false });
        radio("rfkill2", "bluetooth", "1", "0");
        assert_eq!(rfkill.state(), State { there: true, soft: true, hard: false });
        assert_eq!(Rfkill { list: "/no/such".into(), ..rfkill }.state(), State::default());
    }

    #[test]
    fn writes_what_the_kernel_reads() {
        let dir = tempfile::tempdir().unwrap();
        let device = dir.path().join("dev");
        let rfkill = Rfkill { list: dir.path().into(), device: device.clone() };
        assert!(rfkill.set(true).is_err(), "it does not make one");
        std::fs::write(&device, "").unwrap();
        rfkill.set(false).unwrap();
        assert_eq!(std::fs::read(&device).unwrap(), [0, 0, 0, 0, 2, 3, 1, 0]);
        rfkill.set(true).unwrap();
        assert_eq!(std::fs::read(&device).unwrap()[6], 0);
    }
}

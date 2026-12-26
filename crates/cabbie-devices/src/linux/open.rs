//! Opening and grabbing an event node, behind the test-mode guard.
//!
//! [`open`] is the only place cabbie opens an input device. Before it opens
//! anything it reads the device's name from sysfs and checks it against
//! the [`Mode`]: cabbie's own outputs are never opened, and in test mode
//! nothing outside the test prefix is. After opening it checks the name
//! the device itself reports, so a node that was reassigned in between is
//! closed again before it can be grabbed. The guard is here, in the grab
//! path, not in a caller's filter.

use std::fmt;
use std::io;

use evdev::Device;

use crate::linux::sysfs::{self, Roots};
use crate::mode::Mode;

/// Why a device could not be opened or grabbed.
#[derive(Debug)]
pub enum OpenError {
    /// The guard refused the device's name.
    Refused(String),
    /// The device reported another name than sysfs did.
    Changed {
        sysfs: String,
        device: String,
    },
    /// Another program holds a grab (`EBUSY`).
    Busy,
    /// No permission on the node (`EACCES`/`EPERM`).
    Permission(io::Error),
    /// The device went away (`ENOENT`/`ENODEV`).
    Gone(io::Error),
    Io(io::Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Refused(name) => write!(f, "refused to open {name:?} in this mode"),
            OpenError::Changed { sysfs, device } => {
                write!(f, "device reports name {device:?}, sysfs said {sysfs:?}")
            }
            OpenError::Busy => write!(f, "grabbed by another program (EBUSY)"),
            OpenError::Permission(e) | OpenError::Gone(e) | OpenError::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<io::Error> for OpenError {
    fn from(e: io::Error) -> Self {
        const ENODEV: i32 = nix::errno::Errno::ENODEV as i32;
        match e.kind() {
            io::ErrorKind::PermissionDenied => OpenError::Permission(e),
            io::ErrorKind::NotFound => OpenError::Gone(e),
            io::ErrorKind::ResourceBusy => OpenError::Busy,
            _ if e.raw_os_error() == Some(ENODEV) => OpenError::Gone(e),
            _ => OpenError::Io(e),
        }
    }
}

/// The guard: may cabbie open a device with this name in `mode`?
pub fn guard(mode: &Mode, name: &str) -> Result<(), OpenError> {
    if mode.is_own_output(name) || !mode.may_open(name) {
        Err(OpenError::Refused(name.to_owned()))
    } else {
        Ok(())
    }
}

/// Opens `<dev>/input/<event>`, and grabs it when `grab` is set. See the
/// module docs for the checks made first.
pub fn open(roots: &Roots, event: &str, mode: &Mode, grab: bool) -> Result<Device, OpenError> {
    let name = sysfs::read_name(roots, event)?;
    guard(mode, &name)?;
    let device = Device::open(roots.node(event))?;
    let reported = device.name().unwrap_or_default().to_owned();
    if reported != name {
        return Err(OpenError::Changed {
            sysfs: name,
            device: reported,
        });
    }
    guard(mode, &reported)?;
    if grab {
        crate::linux::grab::grab(&device)?;
    }
    Ok(device)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::linux::fake_tree::FakeTree;
    use crate::mode::TestPrefix;

    fn test_mode() -> Mode {
        Mode::Test(TestPrefix::new("cabbie-test-o1").unwrap())
    }

    #[test]
    fn the_guard_refuses_own_outputs_in_every_mode() {
        for mode in [Mode::Normal, test_mode()] {
            for name in [
                "cabbie keyboard",
                "cabbie pointer",
                &mode.output_keyboard(),
                &mode.output_pointer(),
            ] {
                assert!(matches!(guard(&mode, name), Err(OpenError::Refused(n)) if n == name));
            }
        }
    }

    #[test]
    fn the_guard_in_test_mode_allows_only_the_prefix() {
        let m = test_mode();
        assert!(guard(&m, "cabbie-test-o1 kbd").is_ok());
        for name in [
            "AT Translated Set 2 keyboard",
            "cabbie-test-o2 kbd",
            "cabbie-test",
            "",
        ] {
            assert!(
                matches!(guard(&m, name), Err(OpenError::Refused(_))),
                "{name:?}"
            );
        }
        assert!(guard(&Mode::Normal, "AT Translated Set 2 keyboard").is_ok());
    }

    /// The fake tree's event nodes are plain files. If the guard let a
    /// refused name through, opening the file would fail with an I/O
    /// error, not `Refused`, so this proves the refusal happens before any
    /// open, and no real device is ever involved.
    #[test]
    fn open_refuses_by_sysfs_name_before_opening() {
        let tree = FakeTree::new("open-guard");
        tree.add("event3", &fixtures::laptop_keyboard());
        tree.add("event30", &fixtures::cabbie_keyboard("cabbie keyboard"));
        let roots = tree.roots();
        for grab in [false, true] {
            let e = open(&roots, "event3", &test_mode(), grab).unwrap_err();
            assert!(
                matches!(&e, OpenError::Refused(n) if n == "AT Translated Set 2 keyboard"),
                "{e}"
            );
            let e = open(&roots, "event30", &Mode::Normal, grab).unwrap_err();
            assert!(matches!(e, OpenError::Refused(_)), "{e}");
        }
    }

    #[test]
    fn an_allowed_name_reaches_the_open() {
        let tree = FakeTree::new("open-allowed");
        tree.add("event3", &fixtures::laptop_keyboard());
        // A plain file is not an evdev node: the open's ioctls fail.
        let e = open(&tree.roots(), "event3", &Mode::Normal, false).unwrap_err();
        assert!(matches!(e, OpenError::Io(_)), "{e:?}");
    }

    #[test]
    fn a_missing_device_is_gone() {
        let tree = FakeTree::new("open-missing");
        let e = open(&tree.roots(), "event9", &Mode::Normal, false).unwrap_err();
        assert!(matches!(e, OpenError::Gone(_)), "{e:?}");
    }

    #[test]
    fn io_errors_map_to_their_causes() {
        use io::ErrorKind::*;
        assert!(matches!(
            OpenError::from(io::Error::from(PermissionDenied)),
            OpenError::Permission(_)
        ));
        assert!(matches!(
            OpenError::from(io::Error::from(NotFound)),
            OpenError::Gone(_)
        ));
        assert!(matches!(
            OpenError::from(io::Error::from(ResourceBusy)),
            OpenError::Busy
        ));
        let ebusy = io::Error::from_raw_os_error(nix::errno::Errno::EBUSY as i32);
        assert!(matches!(OpenError::from(ebusy), OpenError::Busy));
        let eacces = io::Error::from_raw_os_error(nix::errno::Errno::EACCES as i32);
        assert!(matches!(OpenError::from(eacces), OpenError::Permission(_)));
        let enodev = io::Error::from_raw_os_error(nix::errno::Errno::ENODEV as i32);
        assert!(matches!(OpenError::from(enodev), OpenError::Gone(_)));
        assert!(matches!(
            OpenError::from(io::Error::other("x")),
            OpenError::Io(_)
        ));
    }

    #[test]
    fn errors_read_well() {
        assert_eq!(
            OpenError::Busy.to_string(),
            "grabbed by another program (EBUSY)"
        );
        assert_eq!(
            OpenError::Refused("x".into()).to_string(),
            "refused to open \"x\" in this mode"
        );
        let changed = OpenError::Changed {
            sysfs: "a".into(),
            device: "b".into(),
        };
        assert_eq!(
            changed.to_string(),
            "device reports name \"b\", sysfs said \"a\""
        );
    }
}

//! The errors `com.escapefromny.cabbie1` replies with, and why the service
//! could not start.

use std::fmt;

use crate::BUS_NAME;

/// A method error reply. The D-Bus error names are
/// `com.escapefromny.cabbie1.Error.<variant>` (dbus-contract.md); the
/// message is a human-readable description.
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "com.escapefromny.cabbie1.Error")]
pub enum MethodError {
    /// `SetFeature` named no feature flag.
    UnknownFeature(String),
    /// `SetSetting` named no setting.
    UnknownSetting(String),
    /// `SetSetting`'s value had the wrong variant type, or is not one the
    /// setting allows.
    InvalidValue(String),
}

/// Why the service could not start.
#[derive(Debug)]
pub enum StartError {
    /// Another connection owns `com.escapefromny.cabbie`, usually another
    /// cabbie. The service does not queue for the name: a second daemon
    /// waiting silently would grab nothing yet look alive.
    NameTaken,
    /// Connecting to the bus or exporting the object failed.
    Bus(zbus::Error),
}

impl From<zbus::Error> for StartError {
    fn from(e: zbus::Error) -> Self {
        match e {
            zbus::Error::NameTaken => StartError::NameTaken,
            e => StartError::Bus(e),
        }
    }
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::NameTaken => write!(
                f,
                "{BUS_NAME} is already owned on the session bus; is another cabbie running?"
            ),
            StartError::Bus(e) => write!(f, "cannot serve {BUS_NAME} on the session bus: {e}"),
        }
    }
}

impl std::error::Error for StartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StartError::NameTaken => None,
            StartError::Bus(e) => Some(e),
        }
    }
}

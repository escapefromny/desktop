//! The daemon's record of every input device it knows about.

use std::time::Instant;

use cabbie_core::DeviceId;

use crate::classify::Classified;
use crate::daemon::TypeInfo;
use crate::facts::DeviceFacts;

/// Where a device stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DeviceState {
    /// Grabbed, feeding the engine.
    Grabbed,
    /// A keyboard opened with a key or button down: read without a grab,
    /// and nothing it sends is acted on, until everything on it is
    /// released and its reader grabs it ([`crate::daemon::Opened::Held`]).
    AwaitingRelease { serial: u64 },
    /// Read without a grab, as pointer activity.
    Watched,
    /// Not opened: its classification says to leave it alone.
    Left,
    /// cabbie is disabled; it would be grabbed otherwise.
    Disabled,
    /// Another program holds its grab. Not retried until it is replugged.
    Busy,
    /// No permission yet (a fresh node udev has not finished with);
    /// retried at `retry_at`, `attempts` so far.
    Waiting { attempts: u32, retry_at: Instant },
    /// Opening failed for good.
    Failed(String),
}

/// One device.
#[derive(Clone, Debug)]
pub struct Record {
    /// `eventN`.
    pub event: String,
    /// The engine's id for it, unique for the life of the daemon.
    pub id: DeviceId,
    pub facts: DeviceFacts,
    pub classified: Classified,
    /// For keyboards: the resolved type and the step that decided it.
    pub kbtype: Option<TypeInfo>,
    /// `devices.keypad_exclude` names it.
    pub keypad_excluded: bool,
    pub state: DeviceState,
}

impl Record {
    /// Whether a reader thread is running for it.
    pub fn is_open(&self) -> bool {
        matches!(
            self.state,
            DeviceState::Grabbed | DeviceState::Watched | DeviceState::AwaitingRelease { .. }
        )
    }
}

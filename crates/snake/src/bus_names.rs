//! Claiming snake's well-known names on the session bus.
//!
//! zbus's `connection::Builder::name` requests names with
//! `AllowReplacement | ReplaceExisting | DoNotQueue`, in no fixed order. That
//! lets a second snake (a `cargo run` beside the service, say) take the names
//! from a running one, which keeps running with nothing to serve and never
//! fails, so its unit never restarts it. snake instead claims each name with
//! `DoNotQueue` only: it neither replaces an owner nor lets itself be
//! replaced. Names are claimed in [`NAMES`] order, the unit's `BusName` last,
//! so systemd counts snake as started only once it owns every name.

use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::Connection;

/// The names snake owns, in the order it claims them. The last is the
/// unit's `BusName` (install/snake.service).
pub const NAMES: [&str; 2] = ["com.canonical.AppMenu.Registrar", "com.escapefromny.snake"];

/// The exit status when a name is already owned: EX_UNAVAILABLE from
/// sysexits.h. The unit's `RestartPreventExitStatus` names it, since
/// restarting cannot help while another process holds the name.
pub const EXIT_NAME_TAKEN: i32 = 69;

/// Why a name could not be claimed.
#[derive(Debug)]
pub enum ClaimError {
    /// Another connection owns the name and does not give it up.
    Taken(&'static str),
    /// The bus refused the request for some other reason. Boxed: a
    /// `zbus::Error` is large enough that clippy's `result_large_err`
    /// flags every `Result` carrying it inline.
    Bus(&'static str, Box<zbus::Error>),
}

impl std::fmt::Display for ClaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClaimError::Taken(name) => write!(
                f,
                "{name} is already owned by another process; stop it, or the other snake, and start snake again"
            ),
            ClaimError::Bus(name, err) => write!(f, "could not request {name}: {err}"),
        }
    }
}

impl std::error::Error for ClaimError {}

/// Claims every name in [`NAMES`], in order, stopping at the first that
/// another connection owns. Names claimed before a failure are released
/// when the connection closes, which happens when snake exits.
pub async fn claim(conn: &Connection) -> Result<(), ClaimError> {
    for name in NAMES {
        match conn
            .request_name_with_flags(name, RequestNameFlags::DoNotQueue.into())
            .await
        {
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => {}
            Ok(RequestNameReply::Exists | RequestNameReply::InQueue)
            | Err(zbus::Error::NameTaken) => return Err(ClaimError::Taken(name)),
            Err(err) => return Err(ClaimError::Bus(name, Box::new(err))),
        }
    }
    Ok(())
}

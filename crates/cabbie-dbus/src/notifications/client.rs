//! The `org.freedesktop.Notifications` client.

use std::collections::HashMap;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

use super::Notification;

/// The application name notifications carry.
pub const APP_NAME: &str = "cabbie";

const DESTINATION: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const ICON: &str = "input-keyboard";

/// How long a `Notify` call may take before it counts as failed, so a hung
/// notification daemon cannot stall notifications forever.
pub const NOTIFY_TIMEOUT: Duration = Duration::from_secs(5);

/// Shows notifications. [`BusClient`] is the real one; tests use fakes.
pub trait NotificationClient: Send + 'static {
    /// Shows `n`, replacing the notification with ID `replaces_id` if it
    /// is not 0. Returns the new notification's ID.
    fn notify(&mut self, n: &Notification, replaces_id: u32) -> Result<u32, String>;
}

/// Calls `Notify` on a bus connection.
#[derive(Debug)]
pub struct BusClient {
    connection: Connection,
}

impl BusClient {
    /// A client on its own session-bus connection, with
    /// [`NOTIFY_TIMEOUT`] on every call.
    pub fn session() -> zbus::Result<BusClient> {
        let connection = Builder::session()?.method_timeout(NOTIFY_TIMEOUT).build()?;
        Ok(BusClient::new(connection))
    }

    /// A client on `connection`, which may be shared with the service.
    pub fn new(connection: Connection) -> BusClient {
        BusClient { connection }
    }
}

impl NotificationClient for BusClient {
    fn notify(&mut self, n: &Notification, replaces_id: u32) -> Result<u32, String> {
        let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
        hints.insert("urgency", Value::U8(n.urgency as u8));
        if n.transient {
            hints.insert("transient", Value::Bool(true));
        }
        let actions: Vec<&str> = Vec::new();
        let body = (
            APP_NAME,
            replaces_id,
            ICON,
            n.summary.as_str(),
            n.body.as_str(),
            actions,
            hints,
            -1i32,
        );
        let reply = self
            .connection
            .call_method(Some(DESTINATION), PATH, Some(DESTINATION), "Notify", &body)
            .map_err(|e| e.to_string())?;
        reply.body().deserialize::<u32>().map_err(|e| e.to_string())
    }
}

//! `ZbusTree`: the real AT-SPI tree, over a zbus connection to the
//! accessibility bus. The address comes from `org.a11y.Bus.GetAddress` on
//! the session connection snake already has; the connection is made on
//! first use and dropped (then remade on the next call) when it fails.
//!
//! Read only: this file calls `GetAddress` on `org.a11y.Bus` (with
//! NO_AUTO_START, so it never starts that bus), never touches
//! `org.a11y.Status` (IsEnabled, ScreenReaderEnabled) or the
//! `toolkit-accessibility` setting, so it cannot switch accessibility on.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::Mutex;
use zbus::message::Message;
use zbus::{connection, zvariant, Connection, DBusError};

use super::deadline::within;
use super::tree::{classify_error_name, CallError, NodeRef, Tree};

const A11Y_BUS: &str = "org.a11y.Bus";
const A11Y_BUS_PATH: &str = "/org/a11y/bus";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const ACTION: &str = "org.a11y.atspi.Action";

/// Backstop on every a11y bus call. The client puts its own, shorter
/// deadlines on each call into an app (`Timeouts`: 250 ms reads, 1.5 s
/// DoAction); this only bounds a call made without one.
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(2);
/// Limit on finding and connecting to the a11y bus (GetAddress on the
/// session bus, then the connection). Held under the connection lock, so it
/// must be bounded. The clients connect through `Tree::ready` before any
/// per-call deadline starts, so this, not the 250 ms read deadline, bounds
/// a connect (an a11y bus launched on demand may take longer than a read).
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);

pub struct ZbusTree {
    session: Connection,
    a11y: Mutex<Option<Connection>>,
    generation: AtomicU64,
}

impl ZbusTree {
    /// `session` is the session bus connection (the daemon's own).
    pub fn new(session: Connection) -> Self {
        ZbusTree {
            session,
            a11y: Mutex::new(None),
            generation: AtomicU64::new(0),
        }
    }

    /// The accessibility bus address, as `org.a11y.Bus` reports it. Sent
    /// with NO_AUTO_START: with no owner the session bus answers
    /// ServiceUnknown instead of starting the launcher, so asking (on
    /// focus, or to reconnect after the bus went away) never starts the
    /// accessibility bus (review FX-1).
    pub(crate) async fn address(&self) -> Result<String, CallError> {
        let proxy = zbus::proxy::Builder::<zbus::Proxy>::new(&self.session)
            .destination(A11Y_BUS)
            .and_then(|b| b.path(A11Y_BUS_PATH))
            .and_then(|b| b.interface(A11Y_BUS))
            .map(|b| b.cache_properties(zbus::proxy::CacheProperties::No))
            .map_err(classify)?
            .build()
            .await
            .map_err(classify)?;
        let reply: Option<String> = proxy
            .call_with_flags("GetAddress", zbus::proxy::MethodFlags::NoAutoStart.into(), &())
            .await
            .map_err(classify)?;
        reply.ok_or_else(|| CallError::Other("GetAddress: no reply".into()))
    }

    async fn conn(&self) -> Result<Connection, CallError> {
        let mut slot = self.a11y.lock().await;
        if let Some(conn) = slot.as_ref() {
            return Ok(conn.clone());
        }
        let conn = within(CONNECT_TIMEOUT, self.connect())
            .await
            .ok_or_else(|| {
                CallError::Transport(format!(
                    "no a11y bus connection within {} ms",
                    CONNECT_TIMEOUT.as_millis()
                ))
            })??;
        self.generation.fetch_add(1, Ordering::SeqCst);
        println!("[atspi] connected to the accessibility bus");
        *slot = Some(conn.clone());
        Ok(conn)
    }

    async fn connect(&self) -> Result<Connection, CallError> {
        let address = self.address().await.map_err(|e| match e {
            // No a11y bus at all is not something a retry on this
            // connection fixes; report it as a bus problem either way.
            CallError::Transport(m)
            | CallError::Timeout(m)
            | CallError::Gone(m)
            | CallError::NotSupported(m)
            | CallError::Other(m) => CallError::Transport(format!("GetAddress: {m}")),
        })?;
        connection::Builder::address(address.as_str())
            .map_err(|e| CallError::Transport(format!("{address}: {e}")))?
            .method_timeout(CALL_TIMEOUT)
            .build()
            .await
            .map_err(|e| CallError::Transport(format!("connect {address}: {e}")))
    }

    /// Forgets the connection after a transport failure, so the next call
    /// asks for the address again and reconnects.
    async fn drop_conn(&self) {
        if self.a11y.lock().await.take().is_some() {
            println!("[atspi] accessibility bus connection dropped; will reconnect");
        }
    }

    pub(super) async fn call<B>(
        &self,
        dest: &str,
        path: &str,
        iface: &str,
        method: &str,
        body: &B,
    ) -> Result<Message, CallError>
    where
        B: serde::Serialize + zvariant::DynamicType,
    {
        let conn = self.conn().await?;
        match conn
            .call_method(Some(dest), path, Some(iface), method, body)
            .await
        {
            Ok(m) => Ok(m),
            Err(e) => {
                let err = classify(e);
                if matches!(err, CallError::Transport(_)) {
                    self.drop_conn().await;
                }
                Err(err)
            }
        }
    }
}

pub(crate) fn classify(e: zbus::Error) -> CallError {
    match e {
        zbus::Error::MethodError(name, msg, _) => {
            classify_error_name(name.as_str(), msg.unwrap_or_default())
        }
        zbus::Error::FDO(fdo) => {
            let name = fdo.name().to_string();
            classify_error_name(&name, fdo.to_string())
        }
        // A reply of the wrong shape is the app's problem, not the bus's.
        zbus::Error::Variant(v) => CallError::Other(format!("bad reply: {v}")),
        // zbus's method_timeout expired: the app did not answer, the
        // connection is fine (A1-5). Not a reason to reconnect.
        zbus::Error::InputOutput(io) if io.kind() == std::io::ErrorKind::TimedOut => {
            CallError::Timeout(io.to_string())
        }
        other => CallError::Transport(other.to_string()),
    }
}

impl Tree for ZbusTree {
    async fn children(&self, node: &NodeRef) -> Result<Vec<NodeRef>, CallError> {
        let m = self
            .call(&node.bus_name, &node.path, ACCESSIBLE, "GetChildren", &())
            .await?;
        let kids: Vec<(String, zvariant::OwnedObjectPath)> =
            m.body().deserialize().map_err(classify)?;
        Ok(kids
            .into_iter()
            .map(|(bus, path)| NodeRef::new(bus, path.as_str()))
            .collect())
    }

    async fn role(&self, node: &NodeRef) -> Result<u32, CallError> {
        let m = self
            .call(&node.bus_name, &node.path, ACCESSIBLE, "GetRole", &())
            .await?;
        m.body().deserialize().map_err(classify)
    }

    async fn name(&self, node: &NodeRef) -> Result<String, CallError> {
        let m = self
            .call(
                &node.bus_name,
                &node.path,
                "org.freedesktop.DBus.Properties",
                "Get",
                &(ACCESSIBLE, "Name"),
            )
            .await?;
        let v: zvariant::OwnedValue = m.body().deserialize().map_err(classify)?;
        String::try_from(v).map_err(|e| CallError::Other(format!("Name: {e}")))
    }

    async fn state(&self, node: &NodeRef) -> Result<u64, CallError> {
        let m = self
            .call(&node.bus_name, &node.path, ACCESSIBLE, "GetState", &())
            .await?;
        let words: Vec<u32> = m.body().deserialize().map_err(classify)?;
        let word = |i: usize| u64::from(words.get(i).copied().unwrap_or(0));
        Ok(word(0) | (word(1) << 32))
    }

    async fn interfaces(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        let m = self
            .call(&node.bus_name, &node.path, ACCESSIBLE, "GetInterfaces", &())
            .await?;
        m.body().deserialize().map_err(classify)
    }

    async fn actions(&self, node: &NodeRef) -> Result<Vec<String>, CallError> {
        let m = self
            .call(&node.bus_name, &node.path, ACTION, "GetActions", &())
            .await?;
        let list: Vec<(String, String, String)> = m.body().deserialize().map_err(classify)?;
        Ok(list.into_iter().map(|(name, _desc, _keys)| name).collect())
    }

    async fn do_action(&self, node: &NodeRef, index: i32) -> Result<bool, CallError> {
        let m = self
            .call(&node.bus_name, &node.path, ACTION, "DoAction", &(index,))
            .await?;
        m.body().deserialize().map_err(classify)
    }

    async fn pid_of(&self, bus_name: &str) -> Result<u32, CallError> {
        let m = self
            .call(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "GetConnectionUnixProcessID",
                &(bus_name,),
            )
            .await?;
        m.body().deserialize().map_err(classify)
    }

    async fn ready(&self) -> Result<(), CallError> {
        self.conn().await.map(|_| ())
    }

    fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }
}

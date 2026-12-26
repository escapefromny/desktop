//! The daemon's AT-SPI side (A1 and G1 clients) as resolution uses it.
//!
//! - AT-SPI is used only while the accessibility bus is already running
//!   (`org.a11y.Bus` has an owner on the session bus). snake never starts
//!   it: the check (NameHasOwner) does not activate the service, a focus
//!   that finds no owner makes no AT-SPI call, and the one call snake
//!   makes to `org.a11y.Bus` itself, GetAddress (`atspi::bus`), is sent
//!   with NO_AUTO_START. That last part is what holds after the focus:
//!   `ctx.a11y` is decided once per focus, so when the bus stops later,
//!   a menu open or click for that focus still reaches the client, which
//!   asks for the address again to reconnect and gets ServiceUnknown
//!   instead of a started launcher (review FX-1). snake never switches
//!   accessibility on (the clients only read and DoAction).
//! - Each call runs as a task on the tokio runtime (the clients' locks and
//!   timers are tokio's; zbus runs method handlers on its own executor) and
//!   is awaited for at most `APP_CALL_TIMEOUT` while a menu is built
//!   (S1-2): past it the source is missing. The task itself goes on under
//!   the clients' own deadlines, so a slow first walk still fills the
//!   client's cache for the next menu open. The focus-time reads are not
//!   awaited at all (R4-1): they start as tasks and are handed back
//!   (`LateRead`), the frame is sent without them, and `late_reads` sends
//!   an update when what they give changes it.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use zbus::Connection;

use crate::app_call::{within, APP_CALL_TIMEOUT};
use crate::atspi::gtk3::{Clicked, Gtk3Error, Gtk3Menu, Gtk3MenuClient};
use crate::atspi::{Activated, AtspiClient, AtspiError, WindowInfo};

const A11Y_BUS: &str = "org.a11y.Bus";

/// A focus-time read running as a task: None when it fails. The task
/// goes on whether or not this is awaited.
pub(crate) type LateRead<T> = Pin<Box<dyn Future<Output = Option<T>> + Send>>;

/// A1's focus-time read: the answer to the focus, then the background
/// walk's action names (None when the answer was itself a walk, or the
/// walk failed).
pub(crate) struct ActionsRead {
    pub(crate) answer: LateRead<BTreeSet<String>>,
    pub(crate) walk: LateRead<BTreeSet<String>>,
}

pub(crate) struct A11y {
    session: Connection,
    actions: Arc<AtspiClient>,
    menus: Arc<Gtk3MenuClient>,
    handle: tokio::runtime::Handle,
}

impl std::fmt::Debug for A11y {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("A11y")
    }
}

impl A11y {
    pub(crate) fn new(session: Connection, handle: tokio::runtime::Handle) -> Self {
        A11y {
            actions: Arc::new(AtspiClient::new(session.clone())),
            menus: Arc::new(Gtk3MenuClient::new(session.clone())),
            session,
            handle,
        }
    }

    /// Whether the accessibility bus is running now. A bus that does not
    /// answer in time counts as off.
    pub(crate) async fn is_on(&self) -> bool {
        let ask = async {
            let proxy = zbus::fdo::DBusProxy::new(&self.session).await.ok()?;
            let name = zbus::names::BusName::try_from(A11Y_BUS).ok()?;
            proxy.name_has_owner(name).await.ok()
        };
        within(APP_CALL_TIMEOUT, ask).await.flatten().unwrap_or(false)
    }

    /// The window got the focus: A1's `focus_in`, started now as a task.
    /// Its action names, and when it answered from the window's cached
    /// walk, the action names of the walk the same task makes next
    /// (`rewalk`, B1-13), which replaces that cache entry.
    pub(crate) fn focus_actions(&self, win: &WindowInfo) -> ActionsRead {
        let (client, win) = (self.actions.clone(), win.clone());
        let (tx, rx) = async_channel::bounded(1);
        let task = self.handle.spawn(async move {
            let read = client.focus_in(&win).await;
            let cached = matches!(&read, Ok(snap) if snap.walk.is_none());
            let _ = tx.send(names(read, "focus_in")).await;
            match cached {
                true => names(client.rewalk(&win).await, "background walk"),
                false => None,
            }
        });
        ActionsRead {
            answer: Box::pin(async move { rx.recv().await.ok().flatten() }),
            walk: Box::pin(async move { joined(task.await).flatten() }),
        }
    }

    /// The window's actions now (the menu-open read).
    pub(crate) async fn actions(&self, win: &WindowInfo) -> Option<BTreeSet<String>> {
        let (client, win) = (self.actions.clone(), win.clone());
        let read = self.bounded(async move { client.actions(&win).await }).await?;
        names(read, "actions")
    }

    /// G1's menus for the window, read again on focus: started now as a
    /// task.
    pub(crate) fn focus_menus(&self, win: &WindowInfo) -> LateRead<Vec<Gtk3Menu>> {
        let (client, win) = (self.menus.clone(), win.clone());
        let task = self.handle.spawn(async move { client.focus_in(&win).await });
        Box::pin(async move { gtk3(joined(task.await)?.map(|s| s.menus), "focus_in") })
    }

    /// G1's menus with their current state (the menu-open read).
    pub(crate) async fn menus(&self, win: &WindowInfo) -> Option<Vec<Gtk3Menu>> {
        let (client, win) = (self.menus.clone(), win.clone());
        let read = self.bounded(async move { client.menus(&win).await }).await?;
        gtk3(read.map(|s| s.menus), "menus")
    }

    /// Runs `name` in the window (A1's own deadlines bound it).
    pub(crate) async fn activate(&self, win: &WindowInfo, name: &str) -> Result<Activated, AtspiError> {
        let (client, win, name) = (self.actions.clone(), win.clone(), name.to_string());
        let task = self.handle.spawn(async move { client.activate(&win, &name).await });
        task.await.unwrap_or_else(|e| Err(AtspiError::Call(format!("activation task failed: {e}"))))
    }

    /// Clicks a GTK3 menu item (`n:<path>`) G1 read from the window.
    pub(crate) async fn click(&self, win: &WindowInfo, id: &str) -> Result<Clicked, Gtk3Error> {
        let (client, win, id) = (self.menus.clone(), win.clone(), id.to_string());
        let task = self.handle.spawn(async move { client.click(&win, &id).await });
        task.await.unwrap_or_else(|e| Err(Gtk3Error::Atspi(AtspiError::Call(format!("click task failed: {e}")))))
    }

    /// `fut` as a task, its output if it ends within `APP_CALL_TIMEOUT`.
    async fn bounded<T: Send + 'static>(&self, fut: impl Future<Output = T> + Send + 'static) -> Option<T> {
        self.spawn_bounded(fut).await.unwrap_or(None)
    }

    /// `fut` as a task: its output if it ends within `APP_CALL_TIMEOUT`
    /// (None if the task failed), else the task, still running.
    async fn spawn_bounded<T: Send + 'static>(
        &self,
        fut: impl Future<Output = T> + Send + 'static,
    ) -> Result<Option<T>, tokio::task::JoinHandle<T>> {
        let mut task = self.handle.spawn(fut);
        match within(APP_CALL_TIMEOUT, &mut task).await {
            Some(Ok(out)) => Ok(Some(out)),
            Some(Err(e)) => {
                eprintln!("  [a11y] task failed: {e}");
                Ok(None)
            }
            None => {
                println!("  [a11y] no answer within {APP_CALL_TIMEOUT:?}: AT-SPI source missing");
                Err(task)
            }
        }
    }
}

/// A focus read's task output; None (logged) when the task failed.
fn joined<T>(out: Result<T, tokio::task::JoinError>) -> Option<T> {
    out.inspect_err(|e| eprintln!("  [a11y] task failed: {e}")).ok()
}

fn names(read: Result<crate::atspi::ActionSnapshot, AtspiError>, what: &str) -> Option<BTreeSet<String>> {
    match read {
        Ok(snap) => Some(snap.actions.into_keys().collect()),
        Err(e) => {
            println!("  [a11y] {what}: {e}");
            None
        }
    }
}

fn gtk3(read: Result<Vec<Gtk3Menu>, Gtk3Error>, what: &str) -> Option<Vec<Gtk3Menu>> {
    read.inspect_err(|e| println!("  [gtk3] {what}: {e}")).ok()
}

//! Serving `com.escapefromny.cabbie1` on the session bus.
//!
//! ```no_run
//! # use std::sync::{Arc, Mutex};
//! # use cabbie_dbus::{Control, Log, runtime::RuntimeStore};
//! # fn run(control: impl Control, store: RuntimeStore) -> Result<(), Box<dyn std::error::Error>> {
//! let log: Log = Arc::new(|line| eprintln!("cabbie: {line}"));
//! let runtime = Arc::new(Mutex::new(store));
//! let service = cabbie_dbus::serve_session(control, runtime, log)?;
//! // Later, after a change that started inside the daemon:
//! service.refresh()?;
//! # Ok(()) }
//! ```

mod iface;

use std::fmt;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex};

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo::RequestNameFlags;

use crate::control::Control;
use crate::error::StartError;
use crate::runtime::RuntimeStore;
use crate::status::Status;
use crate::{BUS_NAME, OBJECT_PATH};

use iface::Cabbie;

/// Where the service reports what it cannot return to a caller, such as a
/// failure to save `runtime.toml`: one line, without a trailing newline.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// Serves the interface on the session bus. See [`serve`].
pub fn serve_session<C: Control>(
    control: C,
    runtime: Arc<Mutex<RuntimeStore>>,
    log: Log,
) -> Result<ServiceHandle<C>, StartError> {
    serve(Builder::session()?, control, runtime, log)
}

/// Exports the object on the connection `builder` makes, then takes the
/// well-known name. If another connection owns the name the service does
/// not queue for it: it fails with [`StartError::NameTaken`], and the
/// caller should exit with that message.
///
/// The connection runs on zbus's own executor thread; method calls are
/// handled there one at a time. `SetFeature` and `SetSetting` persist to
/// `runtime`, and a save failure is reported to `log` while the call still
/// succeeds.
pub fn serve<C: Control>(
    builder: Builder<'static>,
    control: C,
    runtime: Arc<Mutex<RuntimeStore>>,
    log: Log,
) -> Result<ServiceHandle<C>, StartError> {
    let connection = builder
        .serve_at(OBJECT_PATH, Cabbie::new(control, runtime, log))?
        .build()?;
    // Requested here rather than with `Builder::name`, which (zbus 5.19)
    // sends no flags and so queues behind an existing owner. DoNotQueue
    // without AllowReplacement: fail now, and never be replaced later.
    connection.request_name_with_flags(BUS_NAME, RequestNameFlags::DoNotQueue.into())?;
    Ok(ServiceHandle {
        connection,
        control: PhantomData,
    })
}

/// The running service. Dropping it closes the connection, which releases
/// the name.
pub struct ServiceHandle<C> {
    connection: Connection,
    control: PhantomData<fn() -> C>,
}

impl<C: Control> ServiceHandle<C> {
    /// Re-reads the status and sends `StatusChanged` if it changed in more
    /// than the focus title since the last call or method. Call it after a
    /// change that started inside the daemon. Returns whether the signal
    /// was sent. Must not be called from inside a [`Control`] method.
    pub fn refresh(&self) -> zbus::Result<bool> {
        self.update(|_| ())
    }

    /// Runs `f` on the control, then refreshes. Returns whether
    /// `StatusChanged` was sent.
    pub fn update(&self, f: impl FnOnce(&mut C)) -> zbus::Result<bool> {
        self.with(|cabbie| f(cabbie.control()))
    }

    /// Sets the config error `Status()` reports: `Some` with
    /// `file:line:col: reason` while the last good config is kept, `None`
    /// once a reload succeeds. Refreshes; returns whether `StatusChanged`
    /// was sent.
    pub fn set_config_error(&self, error: Option<String>) -> zbus::Result<bool> {
        self.with(|cabbie| cabbie.set_config_error(error))
    }

    /// The current status, as `Status()` would return it.
    pub fn status(&self) -> zbus::Result<Status> {
        Ok(self.interface()?.get().current())
    }

    /// The service's bus connection, for other clients in the daemon such
    /// as the notification client.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    fn interface(&self) -> zbus::Result<zbus::blocking::object_server::InterfaceRef<Cabbie<C>>> {
        self.connection
            .object_server()
            .interface::<_, Cabbie<C>>(OBJECT_PATH)
    }

    fn with(&self, f: impl FnOnce(&mut Cabbie<C>)) -> zbus::Result<bool> {
        let iface = self.interface()?;
        let changed = {
            let mut cabbie = iface.get_mut();
            f(&mut cabbie);
            cabbie.changed()
        };
        if changed {
            zbus::block_on(Cabbie::<C>::status_changed(iface.signal_emitter()))?;
        }
        Ok(changed)
    }
}

impl<C> fmt::Debug for ServiceHandle<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceHandle")
            .field("unique_name", &self.connection.unique_name())
            .finish_non_exhaustive()
    }
}

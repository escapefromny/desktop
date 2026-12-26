//! The registry apps put their tray icons in, for when nobody else keeps it.
use std::sync::{Arc, Mutex, PoisonError};

use zbus::blocking::Connection;
use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;

use super::{WATCHER, WATCHER_PATH};

type Names = Arc<Mutex<Vec<String>>>;

struct Watcher(Names);

fn lock(names: &Names) -> std::sync::MutexGuard<'_, Vec<String>> {
    names.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An app gives its bus name, or only a path on the name it calls from.
fn full_name(service: &str, sender: &str) -> String {
    if service.starts_with('/') { format!("{sender}{service}") } else { format!("{service}/StatusNotifierItem") }
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] out: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        let name = full_name(service, header.sender().map_or("", |s| s.as_str()));
        {
            let mut names = lock(&self.0);
            if names.contains(&name) {
                return Ok(());
            }
            names.push(name.clone());
        }
        Self::status_notifier_item_registered(&out, &name).await?;
        Ok(())
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        lock(&self.0).clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(out: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(out: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;
}

/// The registry, while it is ours.
#[derive(Debug)]
pub struct Ours {
    names: Names,
    bus: Connection,
}

impl Ours {
    /// Keeps the registry on `bus`, unless someone does already.
    pub fn start(bus: &Connection) -> zbus::Result<Option<Ours>> {
        let names = Names::default();
        // Served before it is named, so that no app finds it empty-handed.
        bus.object_server().at(WATCHER_PATH, Watcher(names.clone()))?;
        let ours = match bus.request_name_with_flags(WATCHER, RequestNameFlags::DoNotQueue.into()) {
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => true,
            Ok(_) | Err(zbus::Error::NameTaken) => false,
            Err(e) => return Err(e),
        };
        if !ours {
            bus.object_server().remove::<Watcher, _>(WATCHER_PATH)?;
        }
        Ok(ours.then(|| Ours { names, bus: bus.clone() }))
    }

    /// The app at `name` left the bus, and its icons with it.
    pub fn left(&self, name: &str) {
        let start = format!("{name}/");
        let (gone, kept) = lock(&self.names).drain(..).partition::<Vec<_>, _>(|n| n.starts_with(&start));
        *lock(&self.names) = kept;
        for name in gone {
            let _ = self.bus.emit_signal(None::<&str>, WATCHER_PATH, WATCHER, "StatusNotifierItemUnregistered", &name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::full_name;

    #[test]
    fn both_ways_to_register() {
        assert_eq!(full_name("/org/ayatana/x", ":1.7"), ":1.7/org/ayatana/x");
        assert_eq!(full_name("org.kde.StatusNotifierItem-12-1", ":1.7"), "org.kde.StatusNotifierItem-12-1/StatusNotifierItem");
        assert_eq!(full_name(":1.7", ":1.7"), ":1.7/StatusNotifierItem");
    }
}

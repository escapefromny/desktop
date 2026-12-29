use zbus::{interface, zvariant};

use crate::daemon::late_reads::emit_menus_changed;
use crate::state::{MenuSource, Registration, State};

// ---------------------------------------------------------------------------
// Registrar — com.canonical.AppMenu.Registrar (dbusmenu apps)
// ---------------------------------------------------------------------------

pub(crate) struct Registrar {
    pub(crate) state: State,
}

impl Registrar {
    /// Has the bar read again if process `pid` has the focus and no menu
    /// was found for it then: an app may register after its window shows.
    async fn show(&self, pid: u32) {
        let waiting = {
            let focus = self.state.frame.lock().await;
            focus.window.pid == pid && focus.source == MenuSource::None && focus.empty_export == MenuSource::None
        };
        if waiting {
            println!("  it has the focus: emitting MenusChanged");
            emit_menus_changed(&self.state).await;
        }
    }
}

#[interface(name = "com.canonical.AppMenu.Registrar")]
impl Registrar {
    async fn register_window(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        window_id: u32,
        menu_object_path: zvariant::ObjectPath<'_>,
    ) {
        let sender = header
            .sender()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "<unknown>".into());

        let reg = Registration {
            sender: sender.clone(),
            menu_object_path: menu_object_path.to_owned().into(),
        };

        println!(
            "[registrar] RegisterWindow: wid={} sender={} path={}",
            window_id, sender, menu_object_path
        );

        // Store by XID
        self.state
            .registrations
            .lock()
            .await
            .insert(window_id, reg.clone());

        // Also store by sender PID for Wayland fallback matching
        if let Ok(pid) = self
            .state
            .conn
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "GetConnectionUnixProcessID",
                &(sender.as_str(),),
            )
            .await
            .and_then(|reply| reply.body().deserialize::<u32>())
        {
            println!("  sender pid={}", pid);
            self.state.pid_registrations.lock().await.entry(pid).or_default().push((window_id, reg));
            self.show(pid).await;
        }
    }

    async fn unregister_window(&mut self, #[zbus(header)] header: zbus::message::Header<'_>, window_id: u32) {
        println!("[registrar] UnregisterWindow: wid={}", window_id);
        self.state.registrations.lock().await.remove(&window_id);
        // The window's number is the app's own there: another app's stays.
        let Some(sender) = header.sender() else { return };
        self.state.pid_registrations.lock().await.retain(|_, menus| {
            menus.retain(|(id, reg)| *id != window_id || reg.sender != sender.as_str());
            !menus.is_empty()
        });
    }

    async fn get_menu_for_window(
        &self,
        window_id: u32,
    ) -> zbus::fdo::Result<(String, zvariant::OwnedObjectPath)> {
        let regs = self.state.registrations.lock().await;
        match regs.get(&window_id) {
            Some(reg) => Ok((reg.sender.clone(), reg.menu_object_path.clone())),
            None => Err(zbus::fdo::Error::Failed(format!(
                "No menu registered for window {}",
                window_id
            ))),
        }
    }
}

use zbus::{interface, zvariant};

use crate::state::{Registration, State};

// ---------------------------------------------------------------------------
// Registrar — com.canonical.AppMenu.Registrar (dbusmenu apps)
// ---------------------------------------------------------------------------

pub(crate) struct Registrar {
    pub(crate) state: State,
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
            self.state
                .pid_registrations
                .lock()
                .await
                .entry(pid)
                .or_default()
                .push(reg);
        }
    }

    async fn unregister_window(&mut self, window_id: u32) {
        println!("[registrar] UnregisterWindow: wid={}", window_id);
        self.state.registrations.lock().await.remove(&window_id);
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

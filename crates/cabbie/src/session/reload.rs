//! Applying a hot reload (keys.md, Lifecycle): a config that loads goes
//! to the daemon with the runtime toggles layered over it and starts or
//! stops the KVM watcher; either way `config_error` follows the outcome.
//! An invalid change keeps the last good config; the reloader has already
//! sent its one notification.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use cabbie_dbus::reload::{Reload, error_summary};
use cabbie_dbus::runtime::RuntimeStore;
use cabbie_dbus::{Log, ServiceHandle};
use cabbie_devices::daemon::{Control, Reload as DaemonReload};
use cabbie_devices::serve::ServeEvent;

use super::control::{ANSWER_TIMEOUT, Unanswered, ask};
use super::kvm::Kvm;
use super::snapshot::Shared;
use super::{DaemonControl, lock};

/// What a reload touches.
pub struct Reloading {
    pub tx: Sender<ServeEvent>,
    pub service: Arc<ServiceHandle<DaemonControl>>,
    pub runtime: Arc<Mutex<RuntimeStore>>,
    pub kvm: Arc<Mutex<Kvm>>,
    /// Where a failed reload bumps `keymap_generation`; a good one
    /// changes the config and the observer bumps it.
    pub shared: Shared,
    pub log: Log,
}

impl Reloading {
    /// Runs on `cabbie-config-watch` for each reload.
    pub fn apply(&self, reload: Reload) {
        match &reload {
            Reload::Loaded(config) => {
                let (features, settings) = lock(&self.runtime)
                    .state()
                    .apply(config.features(), config.settings());
                let request = Control::Reload(Box::new(DaemonReload {
                    config: config.clone(),
                    features,
                    settings,
                }));
                match ask(&self.tx, request, ANSWER_TIMEOUT) {
                    Ok(()) => {}
                    Err(Unanswered::Gone) => return,
                    Err(Unanswered::Slow) => {
                        (self.log)("the daemon is slow to take the reloaded config")
                    }
                }
                lock(&self.kvm).apply(config.screen_focus().watch);
            }
            Reload::Failed { errors, .. } => {
                (self.log)(&format!(
                    "config not reloaded, keeping the last good one: {}",
                    error_summary(errors)
                ));
                // C1-f counts every reload, good or failed; the refresh
                // below sends StatusChanged since Status now differs.
                lock(&self.shared).bump();
            }
        }
        if let Err(e) = self.service.set_config_error(reload.config_error()) {
            (self.log)(&format!("cannot send StatusChanged: {e}"));
        }
    }
}

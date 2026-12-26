//! A [`NotificationClient`] that records what it is asked to show.

use std::sync::{Arc, Mutex};

use cabbie_dbus::notifications::{Notification, NotificationClient, Notifier};

use super::service::capture;

#[derive(Clone, Debug, Default)]
pub struct Notes {
    pub shown: Arc<Mutex<Vec<Notification>>>,
}

impl NotificationClient for Notes {
    fn notify(&mut self, n: &Notification, _replaces_id: u32) -> Result<u32, String> {
        let mut shown = self.shown.lock().unwrap();
        shown.push(n.clone());
        Ok(shown.len() as u32)
    }
}

impl Notes {
    /// A notifier feeding a fresh recorder.
    pub fn notifier() -> (Notifier, Notes) {
        let notes = Notes::default();
        let (log, _) = capture();
        (Notifier::spawn(notes.clone(), log), notes)
    }

    /// Everything shown so far, after `notifier` has delivered its queue.
    pub fn after(&self, notifier: &Notifier) -> Vec<Notification> {
        notifier.flush();
        self.shown.lock().unwrap().clone()
    }
}

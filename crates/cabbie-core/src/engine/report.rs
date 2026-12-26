//! What the engine can say about itself: the diagnostics report, the
//! decision trace and what is down on the output.

use cabbie_config::Key;

use super::{DeviceId, Engine};
use crate::context::ContextReport;
use crate::trace::Decision;

impl Engine {
    /// What diagnostics shows, for the device a key last came from.
    pub fn context_report(&self) -> ContextReport {
        self.report_for(self.last_device)
    }

    /// The keyboard the last key came from, while it is still added.
    pub fn last_device(&self) -> Option<DeviceId> {
        self.last_device
    }

    /// The report as it reads for `device`: its name, type and the keymaps
    /// active for it. With no device, or one that is not added, the
    /// device fields are empty and no keymap is listed.
    pub fn report_for(&self, device: Option<DeviceId>) -> ContextReport {
        let device = device.and_then(|id| self.devices.iter().position(|d| d.id == id));
        let keymaps = match device {
            Some(i) => {
                let names = self.devices[i].keymaps.iter();
                names
                    .map(|&k| self.config.keymaps()[k].name().to_owned())
                    .collect()
            }
            None => Vec::new(),
        };
        let device = device.map(|i| &self.devices[i]);
        ContextReport {
            wm_class: self.focus.wm_class.clone(),
            app_id: self.focus.app_id.clone(),
            title: self.focus.title.clone(),
            device: device.map_or(String::new(), |d| d.info.name.clone()),
            kbtype: device.map(|d| d.kbtype),
            context: self.context,
            groups: self.groups.clone(),
            keymaps,
        }
    }

    /// How many times a `when` clause's focus-dependent parts have been
    /// evaluated. They are evaluated when the device caches are rebuilt, as
    /// part of each change and when a device is added, never per key.
    pub fn context_evaluations(&self) -> u64 {
        self.evaluations.get()
    }

    /// Starts or stops recording [`Decision`]s (for `cabbie test`).
    /// Recording allocates; it is off by default.
    pub fn set_trace(&mut self, on: bool) {
        self.trace = on.then(Vec::new);
    }

    /// The decisions recorded since the last call.
    pub fn take_trace(&mut self) -> Vec<Decision> {
        self.trace.as_mut().map(std::mem::take).unwrap_or_default()
    }

    pub(crate) fn record(&mut self, decision: Decision) {
        if let Some(t) = &mut self.trace {
            t.push(decision);
        }
    }

    /// Every key that is down on the output, in code order. Once every
    /// input key is up this is empty; anything left is a stuck key.
    pub fn output_down(&self) -> impl Iterator<Item = Key> + '_ {
        self.pressed.iter()
    }
}

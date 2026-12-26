//! Controls of the GTK3 fake tree: injected failures and delays, lazy
//! connect, generations, call counts.

use std::time::Duration;

use super::gtk3_fake::Gtk3Fake;
use crate::atspi::{CallError, NodeRef};

impl Gtk3Fake {
    /// A window's title bar and content as GTK 3.24 lists them under the
    /// frame (dumped headlessly): a GtkHeaderBar set as titlebar (PANEL),
    /// then the content (a GtkBox: FILLER). Popovers come after. Returns
    /// (header bar, content).
    pub fn window_bars(&self, frame: &NodeRef) -> (NodeRef, NodeRef) {
        let header = self.add(frame, super::gtk3_fake::PANEL, "", super::gtk3_fake::ON);
        let content = self.add(frame, super::gtk3_fake::FILLER, "", super::gtk3_fake::ON);
        (header, content)
    }

    /// Makes every `method` call on `node` fail with `err` until cleared.
    pub fn fail(&self, method: &str, node: &NodeRef, err: CallError) {
        self.inner
            .lock()
            .unwrap()
            .fail
            .insert((method.into(), node.clone()), err);
    }

    pub fn clear_fail(&self) {
        self.inner.lock().unwrap().fail.clear();
    }

    /// Makes every `method` call on `node` take `d` before answering (a
    /// DoAction runs first, then answers late).
    pub fn delay(&self, method: &str, node: &NodeRef, d: Duration) {
        self.inner
            .lock()
            .unwrap()
            .delay
            .insert((method.into(), node.clone()), d);
    }

    /// Makes every call (but DoAction and `pid_of`) take `d` before
    /// answering.
    pub fn delay_all(&self, d: Duration) {
        self.inner.lock().unwrap().delay_all = Some(d);
    }

    pub fn clear_delays(&self) {
        let mut i = self.inner.lock().unwrap();
        i.delay.clear();
        i.delay_all = None;
    }

    pub fn answer_do_action(&self, answer: bool) {
        self.inner.lock().unwrap().answer = Some(answer);
    }

    /// Generation 0 until the first call, then 1 (ZbusTree connects lazily).
    pub fn lazy_connect(&self) {
        let mut i = self.inner.lock().unwrap();
        i.generation = 0;
        i.lazy = true;
    }

    pub fn bump_generation(&self) {
        self.inner.lock().unwrap().generation += 1;
    }

    pub fn count(&self, method: &str) -> usize {
        self.inner
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|(m, _)| m == method)
            .count()
    }

    pub fn count_on(&self, method: &str, node: &NodeRef) -> usize {
        let i = self.inner.lock().unwrap();
        i.calls
            .iter()
            .filter(|(m, n)| m == method && n == node)
            .count()
    }

    /// Calls of any method on `bus`.
    pub fn count_bus(&self, bus: &str) -> usize {
        let i = self.inner.lock().unwrap();
        i.calls.iter().filter(|(_, n)| n.bus_name == bus).count()
    }

    pub fn reset_counts(&self) {
        self.inner.lock().unwrap().calls.clear();
    }

    pub fn done(&self) -> Vec<(NodeRef, i32)> {
        self.inner.lock().unwrap().done.clone()
    }
}

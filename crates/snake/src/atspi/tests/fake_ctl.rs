//! Controls of the fake tree: injected failures and delays, call counts.

use super::fake::FakeTree;
use crate::atspi::{CallError, NodeRef};

impl FakeTree {
    /// Makes every `method` call on `node` fail with `err` until cleared.
    pub fn fail(&self, method: &str, node: &NodeRef, err: CallError) {
        self.inner
            .lock()
            .unwrap()
            .fail
            .insert((method.into(), node.clone()), err);
    }

    /// Scripts the next calls of `method` on `node`: each entry is one
    /// call's outcome (None = normal). Afterwards calls answer normally.
    pub fn script(&self, method: &str, node: &NodeRef, outcomes: Vec<Option<CallError>>) {
        let mut i = self.inner.lock().unwrap();
        i.script
            .insert((method.into(), node.clone()), outcomes.into());
    }

    pub fn clear_failures(&self) {
        let mut i = self.inner.lock().unwrap();
        i.fail.clear();
        i.script.clear();
    }

    /// Makes every `method` call on `node` take `d` before answering.
    pub fn delay(&self, method: &str, node: &NodeRef, d: std::time::Duration) {
        let mut i = self.inner.lock().unwrap();
        i.delay.insert((method.into(), node.clone()), d);
    }

    /// Makes every call (but `pid_of`) take `d` before answering.
    pub fn delay_all(&self, d: std::time::Duration) {
        self.inner.lock().unwrap().delay_all = Some(d);
    }

    pub fn clear_delays(&self) {
        let mut i = self.inner.lock().unwrap();
        i.delay.clear();
        i.delay_all = None;
    }

    pub fn answer_do_action(&self, answer: Result<bool, CallError>) {
        self.inner.lock().unwrap().do_action_answer = Some(answer);
    }

    pub fn bump_generation(&self) {
        self.inner.lock().unwrap().generation += 1;
    }

    /// Number of calls of `method` so far.
    pub fn count(&self, method: &str) -> usize {
        self.inner
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|(m, _)| m == method)
            .count()
    }

    pub fn reset_counts(&self) {
        self.inner.lock().unwrap().calls.clear();
    }

    /// DoAction calls that returned, in order.
    pub fn done(&self) -> Vec<(NodeRef, i32)> {
        self.inner.lock().unwrap().done.clone()
    }
}

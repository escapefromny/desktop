//! `AtspiClient::activate`: running an action by name in a window.

use std::time::Instant;

use super::actions::index_of;
use super::client::{ms, Activated, AtspiClient};
use super::deadline::sleep;
use super::focus::{candidates, is_widget_scoped, revalidate, wait_active};
use super::map::WindowInfo;
use super::tree::{CallError, Tree};
use super::walk::is_gaction_name;
use super::{AtspiError, FocusRefusal};

impl<T: Tree> AtspiClient<T> {
    /// Runs `name` in the window. Reads the owning node's list again just
    /// before DoAction and calls it with the index the name had in that
    /// read (lists are live and indexes shift, so a snapshot's index is
    /// never trusted).
    ///
    /// Residual race: AT-SPI addresses actions by index only, so a list
    /// that changes between that read and DoAction (about 1 ms apart, P0.6)
    /// can still make DoAction run whatever is at that index now. Nothing
    /// on the bus can close this; the window is small and needs the app to
    /// enable or disable an action in exactly that moment.
    ///
    /// An action that no cached node lists is an error, never a guess; so
    /// is DoAction answering false. A DoAction that fails is not retried
    /// (it may have run).
    ///
    /// A widget-scoped action (`focus.rs`) runs only on the focused node or
    /// its ancestors, and only once the window has the keyboard (waiting up
    /// to `Timeouts::active_wait`): then the focus check is exact.
    ///
    /// For the integrator (M1b; findings A1-11): a widget-scoped name can
    /// be offered by a read and still not be sent, because the window did
    /// not get the keyboard back or the focus moved inside the window
    /// since that read. That is `NotOnFocus`, and it means "send the
    /// item's keystroke": it reaches the widget GTK has focused, as the
    /// action would. `ActionAbsent` means what it says for every name:
    /// the action is not listed where it would run (a widget-scoped one by
    /// the same focused widget the read saw), so the item is disabled.
    ///
    /// Limits: a walk has `Timeouts::walk`, the wait `active_wait`, the
    /// lookup before DoAction `Timeouts::walk` as a whole, DoAction
    /// `Timeouts::action`; past any of them it is `Timeout`.
    pub async fn activate(&self, win: &WindowInfo, name: &str) -> Result<Activated, AtspiError> {
        if !is_gaction_name(name) {
            // Widget activations (`click`) are not menu actions.
            return Err(AtspiError::ActionAbsent(name.to_string()));
        }
        let started = Instant::now();
        let slot = self.slot(win);
        let mut slot = slot.lock().await;
        // DoAction and the wait for the keyboard have their own limits; the
        // lookup in between (focus check, GetActions) has `Timeouts::walk`
        // as a whole (A1-12).
        let plain = self.timed();
        let lookup = || self.timed_for(self.timeouts.walk, "lookup before DoAction");
        'attempt: for _attempt in 0..2 {
            let walked = self.ensure(&mut slot, win).await?.is_some();
            let entry = slot.as_mut().expect("ensured");
            let scoped = is_widget_scoped(name);
            // The focus the last read offered the action on.
            let captured = entry.focus.node.clone();
            let mut tree = lookup();
            if scoped || !walked {
                let e = &mut *entry;
                let checked = async {
                    if scoped {
                        let was_active = e.focus.active;
                        if !wait_active(&plain, &e.frame, self.timeouts.active_wait).await? {
                            e.focus.active = false;
                            return Ok(None);
                        }
                        if !was_active {
                            sleep(self.timeouts.settle).await;
                        }
                    }
                    let tree = lookup();
                    revalidate(&tree, &e.frame, &e.nodes, &e.ancestors, &mut e.focus).await?;
                    Ok(Some(tree))
                };
                match checked.await {
                    Ok(Some(t)) => tree = t,
                    Ok(None) => return Err(not_on_focus(name, FocusRefusal::WindowInactive)),
                    Err(CallError::Timeout(m)) => return Err(AtspiError::Timeout(m)),
                    Err(CallError::Transport(m)) => {
                        *slot = None;
                        return Err(AtspiError::Bus(m));
                    }
                    Err(_) => {
                        *slot = None;
                        continue 'attempt;
                    }
                }
            }
            // The focus chain first; a widget-scoped action nowhere else.
            for i in candidates(name, &entry.focus, &entry.nodes) {
                let node = entry.nodes[i].node.clone();
                let list = match tree.actions(&node).await {
                    Ok(l) => l,
                    Err(CallError::Timeout(m)) => return Err(AtspiError::Timeout(m)),
                    Err(CallError::Transport(m)) => {
                        *slot = None;
                        return Err(AtspiError::Bus(m));
                    }
                    Err(_) => {
                        *slot = None;
                        continue 'attempt;
                    }
                };
                let Some(index) = index_of(&list, name) else {
                    continue;
                };
                return match plain.do_action(&node, index).await {
                    Ok(true) => {
                        let done = Activated {
                            node,
                            index,
                            elapsed: started.elapsed(),
                        };
                        println!(
                            "[atspi] activated {name} on {} (index {index}) in {:.2} ms",
                            done.node,
                            ms(done.elapsed)
                        );
                        Ok(done)
                    }
                    Ok(false) => Err(AtspiError::ActionRefused(name.to_string())),
                    // It may have run: not retried, and the refs are fine.
                    Err(CallError::Timeout(m)) => Err(AtspiError::Timeout(m)),
                    Err(e) => {
                        *slot = None;
                        Err(AtspiError::Call(format!("DoAction({name}): {e}")))
                    }
                };
            }
            if scoped && entry.focus.node != captured {
                return Err(not_on_focus(name, FocusRefusal::FocusMoved));
            }
            return Err(AtspiError::ActionAbsent(name.to_string()));
        }
        Err(AtspiError::WindowChanged)
    }
}

fn not_on_focus(name: &str, why: FocusRefusal) -> AtspiError {
    AtspiError::NotOnFocus {
        action: name.to_string(),
        why,
    }
}

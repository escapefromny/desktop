//! `Gtk3MenuClient::click`: runs one item of the window's own menus.

use std::time::{Duration, Instant};

use super::cache::{find, Entry};
use super::client::Gtk3MenuClient;
use super::types::{enabled_bits, parse_item_id, state};
use super::{call_error, Gtk3Error, MenuTree};
use crate::atspi::{AtspiError, CallError, NodeRef, Tree, WindowInfo};

/// A successful click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clicked {
    pub node: NodeRef,
    pub label: String,
    /// The action index used, looked up by name just before.
    pub index: i32,
    /// The item was a popover submenu opener (they look like items; see
    /// `mod.rs`): its submenu is now in the cache and the popover was put
    /// back on its main page. Nothing in the app ran.
    pub opened_submenu: bool,
    pub elapsed: Duration,
}

impl<T: MenuTree> Gtk3MenuClient<T> {
    /// Clicks the item `id` (`n:<path>`) of this window's menus: only a
    /// node read from the window's own menus, only while it is enabled,
    /// through its "click" (or "activate") action found by name. A click
    /// whose DoAction timed out may still have run: it is not retried, and
    /// the entry is dropped (a popover may now be on another page).
    pub async fn click(&self, win: &WindowInfo, id: &str) -> Result<Clicked, Gtk3Error> {
        let started = Instant::now();
        let path = parse_item_id(id).ok_or_else(|| Gtk3Error::BadId(id.to_string()))?;
        let slot = self.slot(win);
        let mut slot = slot.lock().await;
        self.ensure(&mut slot, win).await?;
        // The lookup before DoAction, and the submenu read after it, each
        // have `Timeouts::walk` as a whole (A1-12); DoAction its own.
        let tree = self.timed_for(self.timeouts.walk, "lookup before DoAction");
        let entry = slot.as_ref().expect("ensured");
        let (menu_i, item) = entry
            .menus
            .iter()
            .enumerate()
            .find_map(|(i, m)| find(&m.items, path).map(|it| (i, it.clone())))
            .ok_or_else(|| Gtk3Error::UnknownItem(path.to_string()))?;
        if !item.clickable() {
            return Err(Gtk3Error::NotAnItem(path.to_string()));
        }
        let origin = entry.menus[menu_i].origin.clone();
        // Before DoAction: a timeout keeps the entry, a dead bus or a gone
        // node drops it.
        let failed = |slot: &mut Option<Entry>, e: CallError| match e {
            CallError::Timeout(m) => Gtk3Error::Atspi(AtspiError::Timeout(m)),
            CallError::Transport(m) => {
                *slot = None;
                Gtk3Error::Atspi(AtspiError::Bus(m))
            }
            _ => {
                *slot = None;
                Gtk3Error::ItemGone(path.to_string())
            }
        };
        let bits = match tree.state(&item.node).await {
            Ok(b) if b & state::DEFUNCT == 0 => b,
            Ok(_) => return Err(failed(&mut slot, CallError::Gone("DEFUNCT".into()))),
            Err(e) => return Err(failed(&mut slot, e)),
        };
        if !enabled_bits(bits) {
            return Err(Gtk3Error::Disabled(item.label));
        }
        let list = match tree.action_entries(&item.node).await {
            Ok(l) => l,
            Err(e) => return Err(failed(&mut slot, e)),
        };
        let index = super::page::pick_click(&list)
            .ok_or_else(|| Gtk3Error::NoClickAction(item.label.clone()))?
            as i32;
        match self.timed().do_action(&item.node, index).await {
            Ok(true) => {}
            Ok(false) => return Err(Gtk3Error::Refused(item.label)),
            Err(e) => {
                *slot = None;
                return Err(call_error(&format!("clicking {:?}", item.label), e));
            }
        }
        // The item ran: from here on nothing is an error, or a caller
        // could retry and run it twice.
        let tree = self.timed_for(self.timeouts.walk, "read after a click");
        let opened_submenu =
            match super::submenu::after_click(&tree, &mut slot, menu_i, &item, &origin).await {
                Ok(opened) => opened,
                Err(e) => {
                    println!("[gtk3] after clicking {:?}: {e}; cache dropped", item.label);
                    *slot = None;
                    false
                }
            };
        let done = Clicked {
            node: item.node,
            label: item.label,
            index,
            opened_submenu,
            elapsed: started.elapsed(),
        };
        println!(
            "[gtk3] clicked {:?} ({}) in {:.2} ms{}",
            done.label,
            done.node,
            done.elapsed.as_secs_f64() * 1000.0,
            if opened_submenu {
                " (submenu opener)"
            } else {
                ""
            }
        );
        Ok(done)
    }
}

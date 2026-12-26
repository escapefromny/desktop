//! Device lifecycle: adding, opening, retrying, closing and removing.
//!
//! A node is opened only once udev has finished with it
//! ([`crate::daemon::Backend::ready`]): until then it waits on the retry
//! timer, like a node whose permissions are not set yet.

use cabbie_core::{DeviceId, DeviceInfo};

use crate::classify::{Class, Handling, classify, keypad_excluded};
use crate::daemon::core::{MAX_ATTEMPTS, RETRY_INTERVAL};
use crate::daemon::{Daemon, DeviceState, Leds, Opened, Record, Remapper, StartError};
use crate::facts::{LED_CAPSL, LED_NUML};
use crate::kbtype;
use crate::linux::open::OpenError;
use crate::linux::translate::Kind;

impl<R: Remapper> Daemon<R> {
    pub(super) fn index(&self, event: &str) -> Option<usize> {
        self.records.iter().position(|r| r.event == event)
    }

    /// `event` is there: add it. If it is known, read its facts again
    /// (they may have changed) and retry it if it is waiting.
    pub(super) fn add(&mut self, event: &str) -> Result<(), StartError> {
        if let Some(i) = self.index(event) {
            let reopened = self.refresh(i);
            if !reopened && matches!(self.records[i].state, DeviceState::Waiting { .. }) {
                return self.open(i);
            }
            return Ok(());
        }
        let facts = match self.parts.backend.facts(event) {
            Ok(f) => f,
            Err(e) => {
                log::debug!("{event}: cannot read its sysfs attributes: {e}");
                return Ok(());
            }
        };
        let classified = classify(&facts, &self.rules, &self.mode);
        let kbtype = (classified.class == Class::Keyboard)
            .then(|| kbtype::resolve(&facts, &self.rules, &self.settings));
        let id = DeviceId(self.next_id);
        self.next_id += 1;
        self.records.push(Record {
            event: event.to_owned(),
            id,
            keypad_excluded: keypad_excluded(&facts, &self.rules),
            facts,
            classified,
            kbtype,
            state: DeviceState::Left,
        });
        self.open(self.records.len() - 1)
    }

    /// Reads record `i`'s facts again. udev sets a fresh node's group and
    /// adds its `/dev/input/by-id` links only after the node appears, so
    /// the facts read then can lack the links that rules match on. If the
    /// facts changed, the rules are applied again (keys.md, Devices).
    /// Returns whether that closed and opened the device anew.
    pub(super) fn refresh(&mut self, i: usize) -> bool {
        let event = self.records[i].event.clone();
        let facts = match self.parts.backend.facts(&event) {
            Ok(f) => f,
            Err(e) => {
                log::debug!("{event}: cannot read its sysfs attributes again: {e}");
                return false;
            }
        };
        if facts == self.records[i].facts {
            return false;
        }
        log::debug!("{event}: its attributes changed; applying the device rules again");
        self.records[i].facts = facts;
        self.reapply(i)
    }

    /// Opens record `i` as its classification says.
    pub(super) fn open(&mut self, i: usize) -> Result<(), StartError> {
        let kind = match self.records[i].classified.handling {
            Handling::Leave => {
                self.records[i].state = DeviceState::Left;
                return Ok(());
            }
            Handling::Grab { .. } if !self.enabled => {
                self.records[i].state = DeviceState::Disabled;
                return Ok(());
            }
            Handling::Grab { forward_pointer } => Kind::Keyboard { forward_pointer },
            Handling::Watch => Kind::Pointer,
        };
        let r = &self.records[i];
        let (event, id, name) = (r.event.clone(), r.id, r.facts.name.clone());
        if !self.parts.backend.ready(&event) && !self.waited_last(i) {
            // Its by-id links may not be there yet; the retry reads the
            // facts again (`timers`).
            self.wait(i, "udev has not finished with it");
            return Ok(());
        }
        match self.parts.backend.open(&event, id, kind) {
            Ok(Opened::Ready(leds)) => self.opened(i, kind, leds),
            Ok(Opened::Held { serial }) => self.await_release(i, serial),
            Err(OpenError::Busy) => self.busy(i),
            Err(OpenError::Permission(_)) if self.starting => {
                return Err(StartError::Permission {
                    node: format!("/dev/input/{event}"),
                    name,
                });
            }
            Err(OpenError::Permission(e)) => self.wait(i, &e.to_string()),
            Err(OpenError::Gone(e)) => {
                // Its removal is on its way from the hotplug watcher.
                log::debug!("{name} ({event}) went away: {e}");
                self.records[i].state = DeviceState::Failed(e.to_string());
            }
            Err(e) => {
                log::warn!("{name} ({event}): {e}");
                self.records[i].state = DeviceState::Failed(e.to_string());
            }
        }
        Ok(())
    }

    /// Whether record `i` has used every retry but this one. A node udev
    /// still has not finished with by then is opened as it is, as it would
    /// be with nothing to wait for, with a warning.
    fn waited_last(&self, i: usize) -> bool {
        let r = &self.records[i];
        let last = matches!(r.state, DeviceState::Waiting { attempts, .. } if attempts + 1 >= MAX_ATTEMPTS);
        if last {
            log::warn!(
                "{} ({}): udev has not finished with it after {MAX_ATTEMPTS} tries; opening it anyway",
                r.facts.name,
                r.event
            );
        }
        last
    }

    /// Another program holds record `i`'s grab.
    pub(super) fn busy(&mut self, i: usize) {
        let r = &mut self.records[i];
        log::warn!(
            "{} ({}) is grabbed by another program; not retrying until it is replugged",
            r.facts.name,
            r.event
        );
        r.state = DeviceState::Busy;
    }

    fn wait(&mut self, i: usize, error: &str) {
        let now = self.engine.now();
        let r = &mut self.records[i];
        let attempts = match r.state {
            DeviceState::Waiting { attempts, .. } => attempts + 1,
            _ => 1,
        };
        if attempts >= MAX_ATTEMPTS {
            log::warn!("{} ({}): still {error}; giving up", r.facts.name, r.event);
            r.state = DeviceState::Failed(error.to_owned());
        } else {
            r.state = DeviceState::Waiting {
                attempts,
                retry_at: now + RETRY_INTERVAL,
            };
        }
    }

    /// Record `i` is open and watched or grabbed: a grabbed keyboard is
    /// added to the engine and its LEDs read.
    pub(super) fn opened(&mut self, i: usize, kind: Kind, leds: Option<Leds>) {
        let r = &mut self.records[i];
        match kind {
            Kind::Pointer => {
                r.state = DeviceState::Watched;
                log::info!("watching {} ({})", r.facts.name, r.event);
            }
            Kind::Keyboard { .. } => {
                r.state = DeviceState::Grabbed;
                let (id, detected) = (r.id, kbtype::detect(&r.facts, &self.rules).0);
                let kb = r
                    .kbtype
                    .as_ref()
                    .map(|(k, step)| format!("{} ({step})", k.name()));
                log::info!(
                    "grabbed {} ({}) as {}",
                    r.facts.name,
                    r.event,
                    kb.unwrap_or_default()
                );
                let info = DeviceInfo {
                    name: r.facts.name.clone(),
                    detected,
                    keypad_excluded: r.keypad_excluded,
                };
                let has = (
                    r.facts.caps.led.has(LED_NUML),
                    r.facts.caps.led.has(LED_CAPSL),
                );
                self.engine.add_device(id, info);
                self.seed_locks(id, leds, has);
            }
        }
    }

    /// Takes each lock the engine does not know yet from a keyboard just
    /// opened, if it has that lock's LED (`has`: numlock, capslock): an
    /// Apple keyboard's Num Lock LED state, which it has no LED for, says
    /// nothing. A keyboard opened after the first is set to what is known.
    fn seed_locks(&mut self, id: DeviceId, leds: Option<Leds>, has: (bool, bool)) {
        let before = self.locks;
        if let Some(l) = leds {
            let mut now = before.unwrap_or(Leds {
                numlock: false,
                capslock: false,
            });
            let num = has.0 && !self.known.0;
            let caps = has.1 && !self.known.1;
            if num {
                now.numlock = l.numlock;
            }
            if caps {
                now.capslock = l.capslock;
            }
            if num || caps {
                self.known = (self.known.0 || num, self.known.1 || caps);
                self.locks = Some(now);
                self.tell_locks(now);
            }
        }
        if let (Some(_), Some(now)) = (before, self.locks) {
            self.parts.backend.set_leds(id, now);
        }
    }

    /// Closes record `i`'s device, releasing what the engine holds for it
    /// and, for a combo receiver, the buttons forwarded on its behalf that
    /// no other receiver holds.
    pub(super) fn close(&mut self, i: usize) {
        let r = &self.records[i];
        let (id, grabbed) = (r.id, r.state == DeviceState::Grabbed);
        if grabbed {
            self.engine.remove_device(id, &mut self.out);
            self.flush();
        }
        if self.records[i].is_open() {
            self.parts.backend.close(id);
        }
        // After the reader stops, so no late frame presses one again.
        self.release_forwarded(id);
    }

    /// `event` was removed: forget it, so a replug starts afresh.
    pub(super) fn remove(&mut self, event: &str) {
        if let Some(i) = self.index(event) {
            self.remove_at(i);
        }
    }

    /// Record `i`'s device is gone: close it, releasing what is held for
    /// it, and forget it. Its node's removal, if it comes after, finds
    /// nothing; the node coming back is a new device, opened and grabbed
    /// like any other.
    pub(super) fn remove_at(&mut self, i: usize) {
        self.close(i);
        let r = self.records.remove(i);
        log::info!("{} ({}) removed", r.facts.name, r.event);
    }
}

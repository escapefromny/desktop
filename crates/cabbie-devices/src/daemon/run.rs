//! The main loop: messages, timers and output.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Instant;

use cabbie_config::Key;
use cabbie_core::{KeyValue, OutEvent};

use crate::daemon::pacing::{self, Step};
use crate::daemon::{Control, Daemon, DaemonEffect, DeviceMsg, DeviceState, Event, Leds, Remapper};
use crate::linux::translate::activity_of;

impl<R: Remapper> Daemon<R> {
    /// Runs until a [`Control::Shutdown`] arrives or every sender is gone,
    /// then releases everything. Returns why it stopped.
    pub fn run(&mut self, rx: &Receiver<Event<R>>) -> String {
        loop {
            let msg = match self.deadline() {
                Some(t) => match t.checked_duration_since(self.engine.now()) {
                    Some(wait) if !wait.is_zero() => rx.recv_timeout(wait),
                    _ => Err(RecvTimeoutError::Timeout),
                },
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match msg {
                Ok(event) => {
                    if let Some(why) = self.handle(event) {
                        self.shutdown();
                        return why;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.shutdown();
                    return "every sender is gone".to_owned();
                }
            }
            self.timers();
        }
    }

    /// The next time [`Daemon::timers`] has work: the engine's deadline or
    /// a waiting device's retry.
    pub fn deadline(&self) -> Option<Instant> {
        let retries = self.records.iter().filter_map(|r| match r.state {
            DeviceState::Waiting { retry_at, .. } => Some(retry_at),
            _ => None,
        });
        self.engine.next_deadline().into_iter().chain(retries).min()
    }

    /// Runs whatever is due: the engine's timers, and device retries.
    pub fn timers(&mut self) {
        let now = self.engine.now();
        if self.engine.next_deadline().is_some_and(|t| t <= now) {
            self.engine.tick(&mut self.out);
            self.flush();
        }
        let mut retried = false;
        for i in 0..self.records.len() {
            if matches!(self.records[i].state, DeviceState::Waiting { retry_at, .. } if retry_at <= now)
            {
                // Its facts first: udev may have added links since.
                if !self.refresh(i) {
                    // Not starting: a permission error waits again.
                    let _ = self.open(i);
                }
                retried = true;
            }
        }
        if retried {
            self.observe();
        }
    }

    /// Handles one message. Returns the reason to stop, for a shutdown.
    pub fn handle(&mut self, event: Event<R>) -> Option<String> {
        match event {
            Event::Device(msg) => self.device(msg),
            Event::Control(c) => return self.control(c),
        }
        None
    }

    fn control(&mut self, c: Control<R>) -> Option<String> {
        match c {
            Control::Shutdown(why) => return Some(why),
            Control::SetEnabled(on) => self.set_enabled(on),
            Control::DumpDiagnostics => self.dump(),
            Control::Inspect(f) => f(&self.records, self.enabled),
            Control::Run(f) => {
                f(&mut self.engine, &mut self.out);
                self.flush();
            }
            Control::Reload(r) => self.reload(*r),
            Control::Setting(s, v) => self.set_setting(s, v),
        }
        self.observe();
        None
    }

    fn has(&self, dev: cabbie_core::DeviceId, state: DeviceState) -> bool {
        self.records.iter().any(|r| r.id == dev && r.state == state)
    }

    fn grabbed(&self, dev: cabbie_core::DeviceId) -> bool {
        self.has(dev, DeviceState::Grabbed)
    }

    fn device(&mut self, msg: DeviceMsg) {
        match msg {
            DeviceMsg::Key { dev, code, value } => {
                if !self.grabbed(dev) {
                    return;
                }
                log::trace!("in: device {} key {code} value {value}", dev.0);
                if let (Some(key), Some(value)) =
                    (Key::from_code(code), KeyValue::from_evdev(value))
                {
                    let switched = value == KeyValue::Press && self.key_device != Some(dev);
                    if switched {
                        self.key_device = Some(dev);
                    }
                    self.engine.key(dev, key, value, &mut self.out);
                    self.flush();
                    if switched {
                        self.observe();
                    }
                }
            }
            DeviceMsg::Pointer { dev, frame } => {
                if !self.grabbed(dev) {
                    return;
                }
                // Resume a suspended modifier (and, for a click or the
                // wheel, decide an undecided tap-and-hold key) first, so
                // Cmd-click arrives as Ctrl-click (keys.md, Pointer
                // awareness).
                let kind = activity_of(frame.as_slice());
                self.engine.pointer_activity(kind, &mut self.out);
                self.flush();
                match self.parts.sink.pointer(frame.as_slice()) {
                    Ok(()) => self.track_forwarded(dev, frame.as_slice()),
                    Err(e) => log::warn!("writing to the output pointer: {e}"),
                }
            }
            DeviceMsg::Activity { dev, kind } => {
                // Disabled, the engine is not fed; nor from a stale reader.
                if !self.enabled || !self.has(dev, DeviceState::Watched) {
                    return;
                }
                self.engine.pointer_activity(kind, &mut self.out);
                self.flush();
            }
            DeviceMsg::Grabbed { dev, serial, leds } => {
                self.grab_done(dev, serial, leds);
                self.observe();
            }
            DeviceMsg::GrabFailed {
                dev,
                serial,
                busy,
                error,
            } => {
                self.grab_failed(dev, serial, busy, &error);
                self.observe();
            }
            DeviceMsg::Unplugged { dev } => {
                // Before the lookup: the hotplug removal may have come first.
                log::debug!("device {}: its reader saw it unplugged", dev.0);
                if let Some(i) = self.records.iter().position(|r| r.id == dev && r.is_open()) {
                    self.remove_at(i);
                }
                self.observe();
            }
            DeviceMsg::Gone { dev, error } => {
                if let Some(i) = self.records.iter().position(|r| r.id == dev && r.is_open()) {
                    self.close(i);
                    let r = &mut self.records[i];
                    log::info!("{} ({}) stopped: {error}", r.facts.name, r.event);
                    r.state = DeviceState::Failed(error);
                }
                self.observe();
            }
            DeviceMsg::Appeared { event } => {
                // Not starting: a permission error waits instead.
                let _ = self.add(&event);
                self.observe();
            }
            DeviceMsg::Removed { event } => {
                self.remove(&event);
                self.observe();
            }
        }
    }

    /// Writes the engine's output, paced by the engine's throttle, to the
    /// sink. The daemon's own effects run after every step of the batch,
    /// so an emergency release disables only once the engine's releases
    /// are out.
    pub(super) fn flush(&mut self) {
        if self.out.is_empty() {
            return;
        }
        let throttle = self.engine.throttle();
        let events = std::mem::take(&mut self.out);
        if events.iter().any(|e| matches!(e, OutEvent::Effect(_))) {
            // Diagnostics and the like report the state they were asked in.
            self.observe();
        }
        let mut scratch = std::mem::take(&mut self.steps);
        let mut own = Vec::new();
        for step in pacing::schedule(&events, throttle, &mut scratch) {
            match step {
                Step::Wait(d) => self.parts.sleeper.sleep(d),
                Step::Key { key, value } => {
                    log::trace!("out: key {} value {}", key.name(), value as i32);
                    if let Err(e) = self.parts.sink.key(key.code(), value as i32) {
                        log::warn!("writing to the output keyboard: {e}");
                    }
                    if value == KeyValue::Press {
                        self.toggle_lock(key);
                    }
                }
                Step::Effect(effect) => {
                    let engine = &mut self.engine;
                    self.parts
                        .effects
                        .run(effect, &mut || engine.context_line());
                }
                Step::Daemon(effect) => own.push(effect),
            }
        }
        self.steps = scratch;
        self.out = events;
        self.out.clear();
        for effect in own {
            match effect {
                DaemonEffect::EmergencyRelease => {
                    log::warn!("emergency release: disabling");
                    self.set_enabled(false);
                }
                DaemonEffect::DiagnosticsDump => self.dump(),
                DaemonEffect::ToggleEnabled => self.set_enabled(!self.enabled),
            }
            self.observe();
        }
    }

    /// The desktop toggles Caps Lock and Num Lock on the press it receives
    /// from cabbie's keyboard; cabbie follows, tells the engine, and sets
    /// the grabbed keyboards' LEDs, which the desktop cannot reach. A lock
    /// cabbie does not know stays unknown: toggling a guess would only
    /// make the guess look known (R-R1-B-6).
    fn toggle_lock(&mut self, key: Key) {
        const KEY_CAPSLOCK: u16 = 58;
        const KEY_NUMLOCK: u16 = 69;
        let (caps, known) = match key.code() {
            KEY_CAPSLOCK => (true, self.known.1),
            KEY_NUMLOCK => (false, self.known.0),
            _ => return,
        };
        // A known lock has a state (`seed_locks`).
        let Some(mut l) = self.locks.filter(|_| known) else {
            log::trace!("{} pressed while its state is unknown", key.name());
            return;
        };
        if caps {
            l.capslock = !l.capslock;
        } else {
            l.numlock = !l.numlock;
        }
        let before = self.locks.replace(l);
        self.tell_locks(l);
        self.parts.effects.locks_changed(before, l);
        for r in self
            .records
            .iter()
            .filter(|r| r.state == DeviceState::Grabbed)
        {
            self.parts.backend.set_leds(r.id, l);
        }
    }

    /// Tells the engine lock state `l`, each lock only if it is known.
    pub(super) fn tell_locks(&mut self, l: Leds) {
        let (num, caps) = self.known;
        self.engine
            .set_locks(num.then_some(l.numlock), caps.then_some(l.capslock));
    }
}

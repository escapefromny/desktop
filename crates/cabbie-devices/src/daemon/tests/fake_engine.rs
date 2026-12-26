//! The fake engine the daemon tests drive.

use super::*;

/// An engine that echoes every key (passthrough, or synthetic with
/// `synthetic`), releases a device's held keys when it is removed, logs
/// everything else, and emits `on_tick` when ticked. Like the engine, F16
/// releases every held key and emits the emergency release, and F15 emits
/// the diagnostics dump; both are swallowed.
pub struct FakeEngine {
    pub log: Log,
    pub now: Arc<Mutex<Instant>>,
    pub deadline: Option<Instant>,
    pub on_tick: Vec<OutEvent>,
    pub held: Vec<(DeviceId, Key)>,
    pub synthetic: bool,
    pub throttle: Throttle,
}

impl FakeEngine {
    pub fn new(log: Log, now: Arc<Mutex<Instant>>) -> Self {
        FakeEngine {
            log,
            now,
            deadline: None,
            on_tick: Vec::new(),
            held: Vec::new(),
            synthetic: false,
            throttle: Throttle::default(),
        }
    }
}

fn out_key(key: Key, value: KeyValue, source: Source) -> OutEvent {
    OutEvent::Key { key, value, source }
}

impl Remapper for FakeEngine {
    fn add_device(&mut self, id: DeviceId, info: DeviceInfo) {
        push(&self.log, Op::Add(id, info));
    }
    fn remove_device(&mut self, id: DeviceId, out: &mut Vec<OutEvent>) {
        push(&self.log, Op::Remove(id));
        for (_, k) in self.held.iter().filter(|(d, _)| *d == id) {
            out.push(out_key(*k, KeyValue::Release, Source::Passthrough));
        }
        self.held.retain(|(d, _)| *d != id);
    }
    fn key(&mut self, id: DeviceId, key: Key, value: KeyValue, out: &mut Vec<OutEvent>) {
        if key == Key::F16 || key == Key::F15 {
            if value != KeyValue::Press {
                return;
            }
            if key == Key::F16 {
                for (_, k) in self.held.drain(..) {
                    out.push(out_key(k, KeyValue::Release, Source::Passthrough));
                }
                out.push(OutEvent::Effect(Effect::EmergencyDisable));
            } else {
                out.push(OutEvent::Effect(Effect::DiagnosticsDump));
            }
            return;
        }
        match value {
            KeyValue::Press => self.held.push((id, key)),
            KeyValue::Release => self.held.retain(|&h| h != (id, key)),
            KeyValue::Repeat => {}
        }
        let source = if self.synthetic {
            Source::Synthetic
        } else {
            Source::Passthrough
        };
        out.push(out_key(key, value, source));
    }
    fn pointer_activity(&mut self, kind: PointerActivity, _out: &mut Vec<OutEvent>) {
        push(&self.log, Op::Activity(kind));
    }
    fn release_all(&mut self, out: &mut Vec<OutEvent>) {
        push(&self.log, Op::EngineReleaseAll);
        for (_, k) in self.held.drain(..) {
            out.push(out_key(k, KeyValue::Release, Source::Passthrough));
        }
    }
    fn set_locks(&mut self, numlock: Option<bool>, capslock: Option<bool>) {
        push(&self.log, Op::Locks(numlock, capslock));
    }
    fn now(&self) -> Instant {
        *self.now.lock().unwrap()
    }
    fn next_deadline(&self) -> Option<Instant> {
        self.deadline
    }
    fn tick(&mut self, out: &mut Vec<OutEvent>) {
        push(&self.log, Op::Tick);
        self.deadline = None;
        out.append(&mut self.on_tick);
    }
    fn output_down(&self) -> Vec<Key> {
        self.held.iter().map(|&(_, k)| k).collect()
    }
    fn context_line(&mut self) -> String {
        "fake context".into()
    }
    fn throttle(&self) -> Throttle {
        self.throttle
    }
    fn set_config(&mut self, config: Arc<Config>, features: Features, settings: Settings) {
        self.throttle = config.throttle();
        push(&self.log, Op::Reload(features, settings));
    }
    fn set_setting(&mut self, setting: Setting, value: SettingValue) -> Result<(), SettingError> {
        Settings::default().set(setting, value)?;
        push(&self.log, Op::Setting(setting, value));
        Ok(())
    }
}

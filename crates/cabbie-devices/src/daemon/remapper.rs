//! What the daemon needs from the engine, as a trait, so the loop runs
//! against a fake in tests.

use std::sync::Arc;
use std::time::Instant;

use cabbie_config::settings::SettingError;
use cabbie_config::{Config, Features, Key, Setting, SettingValue, Settings, Throttle};
use cabbie_core::{DeviceId, DeviceInfo, Engine, KeyValue, OutEvent, Output, PointerActivity};

/// The engine, as the daemon drives it. Output is appended to `out`.
pub trait Remapper {
    fn add_device(&mut self, id: DeviceId, info: DeviceInfo);
    /// Releases everything held on behalf of `id`.
    fn remove_device(&mut self, id: DeviceId, out: &mut Vec<OutEvent>);
    fn key(&mut self, id: DeviceId, key: Key, value: KeyValue, out: &mut Vec<OutEvent>);
    /// A watched pointer was active, or a combo receiver's pointer events
    /// were forwarded (keys.md, Pointer awareness); `kind` says whether a
    /// button press or the wheel was among them.
    fn pointer_activity(&mut self, kind: PointerActivity, out: &mut Vec<OutEvent>);
    /// Releases every output key that is down and forgets every held
    /// input key (disable, shutdown).
    fn release_all(&mut self, out: &mut Vec<OutEvent>);
    /// The lock state; `None` is a lock no keyboard has told cabbie.
    fn set_locks(&mut self, numlock: Option<bool>, capslock: Option<bool>);
    /// The engine clock's time, which deadlines are measured against.
    fn now(&self) -> Instant;
    fn next_deadline(&self) -> Option<Instant>;
    fn tick(&mut self, out: &mut Vec<OutEvent>);
    /// The output keys the engine believes are down.
    fn output_down(&self) -> Vec<Key>;
    /// The context report as one log line (`log_context`, F15).
    fn context_line(&mut self) -> String;
    /// The throttle output is paced by: the current config's.
    fn throttle(&self) -> Throttle;
    /// A reload: the new config, with every feature and setting as given.
    fn set_config(&mut self, config: Arc<Config>, features: Features, settings: Settings);
    /// A runtime setting; refused if the setting cannot take `value`.
    fn set_setting(&mut self, setting: Setting, value: SettingValue) -> Result<(), SettingError>;
}

/// [`Engine`] as a [`Remapper`]. Its reusable [`Output`] buffer is drained
/// into the daemon's after each call, so passthrough does not allocate.
#[derive(Debug)]
pub struct EngineRemapper {
    engine: Engine,
    scratch: Output,
}

impl EngineRemapper {
    pub fn new(engine: Engine) -> Self {
        EngineRemapper {
            engine,
            scratch: Output::with_capacity(64),
        }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The engine, to read what needs `&mut` (the context report). Its
    /// output methods take an `Output`, so nothing can be emitted through
    /// this; use [`EngineRemapper::apply`] for that.
    pub fn engine_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// Runs `f` on the engine (focus, settings, features, …) and appends
    /// what it emits to `out`. This is the seam for `Control::Run`.
    pub fn apply(&mut self, f: impl FnOnce(&mut Engine, &mut Output), out: &mut Vec<OutEvent>) {
        f(&mut self.engine, &mut self.scratch);
        self.drain(out);
    }

    fn drain(&mut self, out: &mut Vec<OutEvent>) {
        out.extend(self.scratch.drain());
    }
}

impl Remapper for EngineRemapper {
    fn add_device(&mut self, id: DeviceId, info: DeviceInfo) {
        self.engine.add_device(id, info);
    }

    fn remove_device(&mut self, id: DeviceId, out: &mut Vec<OutEvent>) {
        self.engine.remove_device(id, &mut self.scratch);
        self.drain(out);
    }

    fn key(&mut self, id: DeviceId, key: Key, value: KeyValue, out: &mut Vec<OutEvent>) {
        self.engine.key(id, key, value, &mut self.scratch);
        self.drain(out);
    }

    fn pointer_activity(&mut self, kind: PointerActivity, out: &mut Vec<OutEvent>) {
        self.engine.pointer_activity(kind, &mut self.scratch);
        self.drain(out);
    }

    fn release_all(&mut self, out: &mut Vec<OutEvent>) {
        self.engine.release_all(&mut self.scratch);
        self.drain(out);
    }

    fn set_locks(&mut self, numlock: Option<bool>, capslock: Option<bool>) {
        self.engine.set_lock_state(numlock, capslock);
    }

    fn now(&self) -> Instant {
        self.engine.now()
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.engine.next_deadline()
    }

    fn tick(&mut self, out: &mut Vec<OutEvent>) {
        self.engine.tick(&mut self.scratch);
        self.drain(out);
    }

    fn output_down(&self) -> Vec<Key> {
        self.engine.output_down().collect()
    }

    fn context_line(&mut self) -> String {
        self.engine.context_report().one_line()
    }

    fn throttle(&self) -> Throttle {
        self.engine.config().throttle()
    }

    fn set_config(&mut self, config: Arc<Config>, features: Features, settings: Settings) {
        self.engine.set_config(config);
        self.engine.set_toggles(features, settings);
    }

    fn set_setting(&mut self, setting: Setting, value: SettingValue) -> Result<(), SettingError> {
        self.engine.set_setting(setting, value)
    }
}

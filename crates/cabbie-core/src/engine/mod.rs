//! The engine: input key events in, output events out (keys.md, Pipeline).
//!
//! ```
//! use std::sync::Arc;
//! use cabbie_config::{Config, Focus, KbType, Key};
//! use cabbie_core::{DeviceId, DeviceInfo, Engine, KeyValue, Output, SystemClock};
//!
//! let mut engine = Engine::new(Arc::new(Config::default()), Arc::new(SystemClock));
//! let kbd = DeviceId(1);
//! engine.add_device(kbd, DeviceInfo {
//!     name: "Apple Keyboard".into(),
//!     detected: Some(KbType::Apple),
//!     keypad_excluded: false,
//! });
//! let mut out = Output::with_capacity(64);
//! engine.set_focus(Focus { wm_class: "firefox".into(), ..Focus::default() }, &mut out);
//! // The suspend timeout is 0 ms by default, so Cmd goes out at once as Ctrl.
//! engine.key(kbd, Key::LEFTMETA, KeyValue::Press, &mut out);
//! engine.key(kbd, Key::from_name("R").unwrap(), KeyValue::Press, &mut out);
//! // No keymap has Cmd-R, so it goes out through the role defaults: Ctrl-R.
//! assert_eq!(out.len(), 2);
//! ```
//!
//! The engine is single-threaded and pure: the daemon feeds it events
//! from every device and writes what it returns. Focus, features,
//! settings, LEDs and screen focus are set through methods; each change
//! that can alter which keymaps apply rebuilds the per-device caches,
//! so `when` clauses are evaluated once per change, not once per key.

mod active;
mod deadline;
mod diagnose;
mod emit;
mod facts;
mod fixed;
mod held;
mod ibus;
mod mods;
mod pending;
mod press;
mod probe;
mod release;
mod report;
mod reverse;
mod suspend;

pub use diagnose::DIAGNOSTICS_COMBO;
pub use fixed::EMERGENCY_HOLD;
pub use pending::multitap_action;
pub(crate) use reverse::no_keyboard;
pub use suspend::PointerActivity;

use std::cell::Cell;
use std::sync::Arc;
use std::time::Instant;

use cabbie_config::{Config, Context, Features, Focus, KbType, Settings, StateId, StateValue};

use crate::clock::Clock;
use crate::context::{matched_groups, resolve_context};
use crate::env::Environment;
use crate::roles::resolve_kbtype;
use crate::trace::Decision;
use held::Held;
use pending::Tapping;

/// Identifies an input device; the daemon assigns it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct DeviceId(pub u32);

/// What the engine needs to know about a keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    /// The device name, as `when.device` tests it.
    pub name: String,
    /// The type found by the device layer (`devices.override`, name
    /// patterns, a type word), or `None` for a PC keyboard. The engine
    /// applies `kbtype_override` and `pc_layout` on top
    /// ([`crate::roles::resolve_kbtype`]).
    pub detected: Option<KbType>,
    /// `devices.keypad_exclude` names it (keys.md, Devices): no modmap
    /// applies to its keypad keys (`KP*`), so a keypad-like device such as
    /// a gaming mouse's side buttons keeps them as they are.
    pub keypad_excluded: bool,
}

/// One keyboard and the keymaps and modmaps whose focus-dependent `when`
/// parts hold for it.
#[derive(Debug)]
struct Device {
    id: DeviceId,
    info: DeviceInfo,
    kbtype: KbType,
    keymaps: Vec<usize>,
    modmaps: Vec<usize>,
    /// The timeout overrides whose focus-dependent `when` parts hold.
    timeout_overrides: Vec<usize>,
    /// Which of Left Ctrl, Left Alt and Escape are physically down
    /// (`fixed`).
    fixed: u8,
}

/// Why [`Engine::set_state`] refused a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateError {
    /// The config declares no variable with this id.
    Unknown(StateId),
    /// The value is a bool for a string variable or the other way round.
    WrongKind(StateId),
}

/// The remapping engine. See the [module docs](self).
pub struct Engine {
    config: Arc<Config>,
    clock: Arc<dyn Clock>,
    features: Features,
    settings: Settings,
    state: Vec<StateValue>,
    /// Per state variable: set by the action of the key press in progress.
    set_this_press: Vec<bool>,
    env: Environment,
    focus: Focus,
    context: Context,
    groups: Vec<String>,
    screen_focus: bool,
    /// Num Lock and Caps Lock LED state; `None` while the daemon does not
    /// know it.
    numlock: Option<bool>,
    capslock: Option<bool>,
    devices: Vec<Device>,
    held: Vec<Held>,
    pressed: crate::output::Pressed,
    tapping: Option<Tapping>,
    /// The output modifiers a `bind` holds (keys.md, Bound output).
    bound: mods::ModKeys,
    /// When the pointer was last active.
    pointer_at: Option<Instant>,
    /// The keyboard holding the emergency chord, and since when.
    emergency: Option<(DeviceId, Instant)>,
    /// The keyboard and time of a first tap of the diagnostics combo.
    diagnostics_at: Option<(DeviceId, Instant)>,
    last_device: Option<DeviceId>,
    trace: Option<Vec<Decision>>,
    evaluations: Cell<u64>,
    /// Whether IBus is running, so `unicode` actions can type (`ibus`).
    ibus: bool,
    /// While a press resolves the pending tap-and-hold keys: whether that
    /// changed the modifiers (`pending`).
    deferred_change: Option<bool>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("focus", &self.focus)
            .field("context", &self.context)
            .field("devices", &self.devices.len())
            .field("held", &self.held.len())
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// An engine for `config`, with its features, settings and state
    /// defaults, no focus (context `gui`, empty app) and no devices.
    pub fn new(config: Arc<Config>, clock: Arc<dyn Clock>) -> Engine {
        let mut engine = Engine {
            features: config.features(),
            settings: *config.settings(),
            state: Vec::new(),
            set_this_press: Vec::new(),
            config,
            clock,
            env: Environment::default(),
            focus: Focus::default(),
            context: Context::Gui,
            groups: Vec::new(),
            screen_focus: true,
            numlock: None,
            capslock: None,
            devices: Vec::new(),
            held: Vec::with_capacity(32),
            pressed: Default::default(),
            tapping: None,
            bound: mods::ModKeys::EMPTY,
            pointer_at: None,
            emergency: None,
            diagnostics_at: None,
            last_device: None,
            trace: None,
            evaluations: Cell::new(0),
            ibus: true,
            deferred_change: None,
        };
        engine.reset_state();
        engine.refocus();
        engine
    }

    /// Swaps in a new config (a reload). Features and settings keep their
    /// runtime values; state variables go back to the new defaults; any
    /// pending multitap or diagnostics tap is dropped. Held keys stay held.
    pub fn set_config(&mut self, config: Arc<Config>) {
        self.config = config;
        self.tapping = None;
        self.diagnostics_at = None;
        self.reset_state();
        self.refocus();
    }

    pub fn config(&self) -> &Arc<Config> {
        &self.config
    }

    fn reset_state(&mut self) {
        self.state = self.config.states().defaults();
        self.set_this_press = vec![false; self.state.len()];
    }

    /// Recomputes everything derived from focus, and the device lists.
    fn refocus(&mut self) {
        self.context = resolve_context(&self.config, &self.focus);
        self.groups = matched_groups(&self.config, &self.focus);
        self.rebuild_all();
    }

    /// Adds a keyboard, or replaces the info of one already added.
    pub fn add_device(&mut self, id: DeviceId, info: DeviceInfo) {
        let kbtype = resolve_kbtype(&self.settings, info.detected);
        let device = Device {
            id,
            info,
            kbtype,
            keymaps: Vec::new(),
            modmaps: Vec::new(),
            timeout_overrides: Vec::new(),
            fixed: 0,
        };
        let dev = match self.devices.iter().position(|d| d.id == id) {
            Some(i) => {
                self.devices[i] = device;
                i
            }
            None => {
                self.devices.push(device);
                self.devices.len() - 1
            }
        };
        self.rebuild(dev);
    }

    /// The resolved keyboard type of a device.
    pub fn device_kbtype(&self, id: DeviceId) -> Option<KbType> {
        self.devices.iter().find(|d| d.id == id).map(|d| d.kbtype)
    }

    /// The engine clock's current time, which [`Engine::next_deadline`]
    /// is measured against.
    pub fn now(&self) -> Instant {
        self.clock.now()
    }
}

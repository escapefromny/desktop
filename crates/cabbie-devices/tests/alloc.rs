//! Forwarding a combo receiver's pointer frames does not allocate (keys.md,
//! Constraints: the hot path does not allocate): neither the device thread's
//! translation nor the daemon's handling of a frame, once warm.
//!
//! A counting global allocator is the only way to observe this, which
//! needs `unsafe impl GlobalAlloc`; it forwards to the system allocator.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cabbie_config::{Config, Source, Sources};
use cabbie_core::{DeviceId, Effect, Engine, ManualClock};
use cabbie_devices::Mode;
use cabbie_devices::daemon::{
    Backend, Daemon, DeviceMsg, Effects, EngineRemapper, Event, Leds, Opened, Parts, RawEvent,
    Sink, Sleeper,
};
use cabbie_devices::facts::{Bits, Caps, DeviceFacts, EV_KEY, EV_REL};
use cabbie_devices::linux::open::OpenError;
use cabbie_devices::linux::translate::{EV_SYN, Kind, SYN_REPORT, Translator};

struct Counting;

thread_local! {
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

// SAFETY: every call forwards to `System` unchanged; the counter is a
// thread-local `Cell`, which neither allocates nor re-enters the allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        // SAFETY: the caller upholds `alloc`'s contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller upholds `dealloc`'s contract.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        // SAFETY: the caller upholds `realloc`'s contract.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocations() -> u64 {
    COUNT.with(Cell::get)
}

fn ev(kind: u16, code: u16, value: i32) -> RawEvent {
    RawEvent { kind, code, value }
}

/// A mouse frame: motion, a wheel step and a button.
fn frame_events(i: i32) -> [RawEvent; 5] {
    [
        ev(EV_REL, 0, i % 7 - 3),
        ev(EV_REL, 1, 2),
        ev(EV_REL, 8, -1),
        ev(EV_KEY, 0x110, i % 2),
        ev(EV_SYN, SYN_REPORT, 0),
    ]
}

#[test]
fn translating_pointer_frames_does_not_allocate() {
    let mut t = Translator::new(
        DeviceId(1),
        Kind::Keyboard {
            forward_pointer: true,
        },
    );
    let mut out = Vec::with_capacity(16);
    let now = Instant::now();
    let before = allocations();
    for i in 0..1000 {
        for e in frame_events(i) {
            t.feed(e, now, &mut out);
        }
        assert_eq!(out.len(), 1);
        out.clear();
    }
    assert_eq!(allocations() - before, 0);
}

/// A sink that writes nowhere and keeps nothing.
struct NullSink;

impl Sink for NullSink {
    fn key(&mut self, _code: u16, _value: i32) -> io::Result<()> {
        Ok(())
    }
    fn pointer(&mut self, _events: &[RawEvent]) -> io::Result<()> {
        Ok(())
    }
    fn release_all(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct NoSleep;

impl Sleeper for NoSleep {
    fn sleep(&mut self, _d: Duration) {}
}

struct NoEffects;

impl Effects for NoEffects {
    fn run(&mut self, _effect: Effect, _context: &mut dyn FnMut() -> String) {}
    fn locks_changed(&mut self, _before: Option<Leds>, _after: Leds) {}
}

/// One combo receiver, `event9`.
struct OneCombo;

impl Backend for OneCombo {
    fn list(&mut self) -> io::Result<Vec<String>> {
        Ok(vec!["event9".into()])
    }
    fn facts(&mut self, _event: &str) -> io::Result<DeviceFacts> {
        let mut key = Bits::default();
        for code in (1..=88).chain([0x110, 0x111]) {
            key.set(code);
        }
        Ok(DeviceFacts {
            node: "/dev/input/event9".into(),
            devpath: "/devices/pci0000:00/usb1/1-2/1-2:1.0/input/input9".into(),
            name: "Wireless Combo Receiver".into(),
            bus: 0x03,
            caps: Caps {
                ev: Bits::of(&[0, EV_KEY, EV_REL]),
                key,
                rel: Bits::of(&[0, 1, 8]),
                ..Caps::default()
            },
            ..DeviceFacts::default()
        })
    }
    fn open(&mut self, _event: &str, _dev: DeviceId, _kind: Kind) -> Result<Opened, OpenError> {
        Ok(Opened::Ready(None))
    }
    fn close(&mut self, _dev: DeviceId) {}
    fn set_leds(&mut self, _dev: DeviceId, _leds: Leds) {}
}

#[test]
fn the_daemon_forwards_pointer_frames_without_allocating() {
    let sources = Sources {
        settings: Some(Source::new("settings.toml", "")),
        ..Sources::default()
    };
    let config = Arc::new(Config::from_sources(&sources).unwrap());
    let clock = Arc::new(ManualClock::new(Instant::now()));
    let engine = EngineRemapper::new(Engine::new(config.clone(), clock));
    let parts = Parts {
        sink: Box::new(NullSink),
        sleeper: Box::new(NoSleep),
        backend: Box::new(OneCombo),
        effects: Box::new(NoEffects),
    };
    let mut daemon = Daemon::new(
        engine,
        parts,
        config.devices().clone(),
        *config.settings(),
        Mode::Normal,
    );
    daemon.start().unwrap();
    let dev = daemon.records()[0].id;
    let mut t = Translator::new(
        dev,
        Kind::Keyboard {
            forward_pointer: true,
        },
    );
    let mut out = Vec::with_capacity(16);
    let mut msgs = Vec::with_capacity(2000);
    for i in 0..2000 {
        for e in frame_events(i) {
            t.feed(e, Instant::now(), &mut out);
        }
        msgs.extend(out.drain(..).map(Event::Device));
    }
    assert!(matches!(msgs[0], Event::Device(DeviceMsg::Pointer { .. })));
    let mut msgs = msgs.into_iter();
    // Warm up, then count.
    for msg in msgs.by_ref().take(1000) {
        assert_eq!(daemon.handle(msg), None);
    }
    let before = allocations();
    for msg in msgs {
        assert_eq!(daemon.handle(msg), None);
    }
    assert_eq!(allocations() - before, 0);
}

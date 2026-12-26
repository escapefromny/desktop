//! The passthrough hot path does not allocate: once caches are warm, keys
//! that go out through the role defaults or are remapped to a chord, from
//! more than one keyboard, cost no heap allocation.
//!
//! A counting global allocator is the only way to observe this, which
//! needs `unsafe impl GlobalAlloc`; it forwards to the system allocator.
#![allow(unsafe_code)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cabbie_core::{DeviceInfo, KeyValue, PointerActivity};
use common::*;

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

#[test]
fn passthrough_and_chord_remaps_do_not_allocate() {
    let modmap = "[[modmap]]\nname = \"m\"\n[modmap.map]\nKP1 = \"F1\"\n";
    let rows = "\"Cmd-Left\" = \"Home\"\n\"Option-Left\" = \"Ctrl-Left\"";
    let cfg = config(&[
        ("groups.toml", GROUPS),
        ("modmaps/m.toml", modmap),
        (
            "keymaps/10.toml",
            &keymap("gui", "{ context = \"gui\" }", rows),
        ),
        (
            "keymaps/20.toml",
            &keymap("pad", "{ numlock = true }", "F1 = \"F2\""),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.engine.add_device(
        KBD2,
        DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Windows),
            keypad_excluded: false,
        },
    );
    rig.focus("org.gnome.Calculator");
    let keys = [
        "A",
        "LEFTMETA",
        "C",
        "LEFT",
        "LEFTALT",
        "LEFTSHIFT",
        "KP1",
        "RIGHTALT",
        "E",
    ]
    .map(key);
    let play = |rig: &mut Rig| {
        for dev in [KBD, KBD2] {
            for &k in &keys {
                rig.engine.key(dev, k, KeyValue::Press, &mut rig.out);
            }
            rig.engine.key(dev, keys[0], KeyValue::Repeat, &mut rig.out);
            for &k in keys.iter().rev() {
                rig.engine.key(dev, k, KeyValue::Release, &mut rig.out);
            }
        }
        rig.out.clear();
    };
    play(&mut rig); // warm the caches
    let before = allocations();
    for _ in 0..50 {
        play(&mut rig);
    }
    assert_eq!(allocations() - before, 0, "the hot path allocated");
    rig.assert_nothing_down();
}

#[test]
fn timing_paths_do_not_allocate() {
    // Held chords, their repeats and re-evaluation, a bind, the suspend
    // timeout, pointer activity, the emergency-chord tracking, deadlines
    // and pacing passthrough into a reused buffer.
    let settings = "[[timeouts.override]]\nwhen = { app = \"firefox\" }\nsuspend_ms = 100\n";
    let rows = "\"Cmd-J\" = \"Ctrl-Right\"\n\"Shift-Cmd-J\" = \"Ctrl-Shift-Right\"\n\"Cmd-Tab\" = { bind = \"Alt-Tab\" }";
    let cfg = config(&[
        ("settings.toml", settings),
        ("keymaps/10.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus("firefox");
    let mut steps = Vec::with_capacity(64);
    let [cmd, j, shift, tab, ctrl, alt, esc, a] = [
        "LEFTMETA",
        "J",
        "LEFTSHIFT",
        "TAB",
        "LEFTCTRL",
        "LEFTALT",
        "ESC",
        "A",
    ]
    .map(key);
    let play = |rig: &mut Rig, steps: &mut Vec<cabbie_core::pacing::Step>| {
        let e = &mut rig.engine;
        let out = &mut rig.out;
        e.key(KBD, cmd, KeyValue::Press, out);
        e.key(KBD, j, KeyValue::Press, out);
        e.key(KBD, j, KeyValue::Repeat, out);
        e.key(KBD, shift, KeyValue::Press, out); // re-evaluated as Shift-Cmd-J
        e.key(KBD, j, KeyValue::Repeat, out);
        e.key(KBD, shift, KeyValue::Release, out);
        e.key(KBD, j, KeyValue::Release, out);
        e.key(KBD, tab, KeyValue::Press, out);
        e.key(KBD, tab, KeyValue::Release, out);
        e.key(KBD, tab, KeyValue::Press, out);
        e.key(KBD, tab, KeyValue::Release, out);
        e.key(KBD, cmd, KeyValue::Release, out);
        // A suspended role that times out, then a click.
        e.key(KBD, cmd, KeyValue::Press, out);
        let _ = e.next_deadline();
        rig.clock.advance(std::time::Duration::from_millis(100));
        e.tick(out);
        e.pointer_activity(PointerActivity::Motion, out);
        e.pointer_activity(PointerActivity::Button, out);
        e.key(KBD, cmd, KeyValue::Release, out);
        // The emergency chord, let go of in time.
        for k in [ctrl, alt, esc] {
            e.key(KBD, k, KeyValue::Press, out);
        }
        let _ = e.next_deadline();
        for k in [esc, alt, ctrl] {
            e.key(KBD, k, KeyValue::Release, out);
        }
        e.tick(out);
        out.clear();
        // Passthrough through the pacing scheduler.
        e.key(KBD, a, KeyValue::Press, out);
        e.key(KBD, a, KeyValue::Repeat, out);
        e.key(KBD, a, KeyValue::Release, out);
        steps.clear();
        cabbie_core::pacing::schedule(out.events(), e.config().throttle(), steps);
        out.clear();
    };
    play(&mut rig, &mut steps); // warm the caches
    let before = allocations();
    for _ in 0..50 {
        play(&mut rig, &mut steps);
    }
    assert_eq!(allocations() - before, 0, "a timing path allocated");
    assert_eq!(steps.len(), 3);
    rig.assert_nothing_down();
}

#[test]
fn the_counter_sees_allocations() {
    let before = allocations();
    let v: Vec<u8> = Vec::with_capacity(16);
    assert!(allocations() > before);
    drop(v);
}

//! The stuck-key property test (keys.md, Test plan): random input streams
//! on two keyboards, mixed with focus changes, suspends and their
//! timeouts, binds, held chords, repeats, pointer activity, screen-focus
//! flips, release_all, reloads (alternating between two configs with
//! different keymap and modmap counts) and keyboard removal. Whenever no input key
//! is held, no output key may be down; and the output stream never
//! releases or repeats a key that is not down.
//!
//! `CABBIE_STUCK_CASES` raises the case count (never below 10,000);
//! `CABBIE_STUCK_SEED` (decimal or `0x` hex) changes the base seed. A
//! failure prints the base seed, the case number and the operations.

mod common;
mod stuck_support;

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cabbie_config::{Config, Focus, Key};
use cabbie_core::{DeviceId, Engine, KeyValue, ManualClock, OutEvent, Output, PointerActivity};
use stuck_support::{APPS, DEVICES, KEYS, Rng, info, the_config, the_small_config};

const FLOOR: usize = 10_000;
const DEFAULT_SEED: u64 = 0x5eed_cab0_51e5_0001;

/// One case's world: the engine, what the test holds physically, and the
/// output as the events say it is.
struct World<'a> {
    engine: Engine,
    clock: Arc<ManualClock>,
    out: Output,
    held: BTreeSet<(DeviceId, Key)>,
    present: [bool; 2],
    down: BTreeSet<Key>,
    /// The config the next reload swaps in; the reload keeps the current
    /// one here, so reloads alternate between the two.
    other: Arc<Config>,
    log: Option<&'a mut Vec<String>>,
}

impl World<'_> {
    fn note(&mut self, what: impl FnOnce() -> String) {
        if let Some(log) = &mut self.log {
            log.push(what());
        }
    }

    /// Applies the output so far to `down`, checking each event.
    fn absorb(&mut self) -> Result<(), String> {
        for e in self.out.drain() {
            if let OutEvent::Key { key, value, .. } = e {
                match value {
                    KeyValue::Press => {
                        self.down.insert(key);
                    }
                    KeyValue::Release if !self.down.remove(&key) => {
                        return Err(format!("released {key}, which was not down"));
                    }
                    KeyValue::Repeat if !self.down.contains(&key) => {
                        return Err(format!("repeated {key}, which was not down"));
                    }
                    _ => {}
                }
            }
        }
        let engine: BTreeSet<Key> = self.engine.output_down().collect();
        if engine != self.down {
            return Err(format!(
                "engine says {engine:?} down, events say {:?}",
                self.down
            ));
        }
        if self.held.is_empty() && !self.down.is_empty() {
            return Err(format!("no input key held, but {:?} down", self.down));
        }
        Ok(())
    }

    /// Advances to `end`, ticking at every deadline on the way.
    fn run_until(&mut self, end: Instant) -> Result<(), String> {
        for _ in 0..64 {
            let Some(at) = self.engine.next_deadline().filter(|&at| at <= end) else {
                break;
            };
            let now = self.engine.now();
            if at > now {
                self.clock.advance(at - now);
            }
            self.engine.tick(&mut self.out);
            self.absorb()?;
        }
        let now = self.engine.now();
        if end > now {
            self.clock.advance(end - now);
        }
        self.engine.tick(&mut self.out);
        self.absorb()
    }

    fn step(&mut self, rng: &mut Rng) -> Result<(), String> {
        let roll = rng.below(100);
        let devs: Vec<usize> = (0..2).filter(|&i| self.present[i]).collect();
        match roll {
            0..=34 if !devs.is_empty() => {
                let d = DEVICES[*rng.pick(&devs)];
                let key = Key::from_name(rng.pick(KEYS)).expect("named");
                if self.held.insert((d, key)) {
                    self.note(|| format!("down {} {key}", d.0));
                    self.engine.key(d, key, KeyValue::Press, &mut self.out);
                }
            }
            0..=67 if !self.held.is_empty() => {
                let held: Vec<_> = self.held.iter().copied().collect();
                let (d, key) = *rng.pick(&held);
                if roll < 60 {
                    self.held.remove(&(d, key));
                    self.note(|| format!("up {} {key}", d.0));
                    self.engine.key(d, key, KeyValue::Release, &mut self.out);
                } else {
                    self.note(|| format!("repeat {} {key}", d.0));
                    self.engine.key(d, key, KeyValue::Repeat, &mut self.out);
                }
            }
            68..=79 => {
                let ms =
                    [0, 1, 50, 69, 70, 199, 200, 299, 300, 500, 999, 1000, 2000][rng.below(13)];
                self.note(|| format!("wait {ms}"));
                let end = self.engine.now() + Duration::from_millis(ms);
                self.run_until(end)?;
            }
            80..=84 => {
                let app = *rng.pick(APPS);
                let title = if rng.below(2) == 0 { "" } else { "doc" };
                self.note(|| format!("focus {app} {title:?}"));
                let focus = Focus {
                    app_id: app.into(),
                    wm_class: app.into(),
                    title: title.into(),
                };
                self.engine.set_focus(focus, &mut self.out);
            }
            85..=89 => {
                let kind = [PointerActivity::Motion, PointerActivity::Button][rng.below(2)];
                self.note(|| format!("pointer {kind:?}"));
                self.engine.pointer_activity(kind, &mut self.out);
            }
            90..=92 => {
                let on = !self.engine.screen_focus();
                self.note(|| format!("screen focus {on}"));
                self.engine.set_screen_focus(on, &mut self.out);
            }
            93..=95 if !devs.is_empty() => {
                let i = *rng.pick(&devs);
                self.note(|| format!("remove {}", DEVICES[i].0));
                self.engine.remove_device(DEVICES[i], &mut self.out);
                self.present[i] = false;
                self.held.retain(|&(d, _)| d != DEVICES[i]);
            }
            96..=97 => {
                if let Some(i) = (0..2).find(|&i| !self.present[i]) {
                    self.note(|| format!("add {}", DEVICES[i].0));
                    self.engine.add_device(DEVICES[i], info(DEVICES[i]));
                    self.present[i] = true;
                }
            }
            98 => {
                self.note(|| "release_all".into());
                self.engine.release_all(&mut self.out);
            }
            _ => {
                // A reload, with IBus coming or going, so the unicode
                // fall-through stays under the invariant too.
                let ibus = rng.below(2) == 0;
                self.note(|| format!("reload, ibus {ibus}"));
                let config = std::mem::replace(&mut self.other, Arc::clone(self.engine.config()));
                self.engine.set_config(config);
                self.engine.set_ibus_running(ibus);
            }
        }
        self.absorb()
    }

    /// Releases every held key, then lets every deadline pass.
    fn finish(&mut self, rng: &mut Rng) -> Result<(), String> {
        while !self.held.is_empty() {
            let held: Vec<_> = self.held.iter().copied().collect();
            let (d, key) = *rng.pick(&held);
            self.held.remove(&(d, key));
            self.note(|| format!("final up {} {key}", d.0));
            self.engine.key(d, key, KeyValue::Release, &mut self.out);
            self.absorb()?;
        }
        let end = self.engine.now() + Duration::from_secs(10);
        self.run_until(end)?;
        self.engine.flush(&mut self.out);
        self.absorb()?;
        if !self.down.is_empty() {
            return Err(format!("stuck after the end: {:?}", self.down));
        }
        Ok(())
    }
}

fn run_case(
    configs: &[Arc<Config>; 2],
    seed: u64,
    log: Option<&mut Vec<String>>,
) -> Result<(), String> {
    let mut rng = Rng(seed);
    let clock = Arc::new(ManualClock::new(Instant::now()));
    let first = rng.below(2);
    let mut engine = Engine::new(Arc::clone(&configs[first]), clock.clone());
    for d in DEVICES {
        engine.add_device(d, info(d));
    }
    let mut w = World {
        engine,
        clock,
        out: Output::with_capacity(256),
        held: BTreeSet::new(),
        present: [true; 2],
        down: BTreeSet::new(),
        other: Arc::clone(&configs[1 - first]),
        log,
    };
    let app = *rng.pick(APPS);
    w.engine.set_focus(
        Focus {
            wm_class: app.into(),
            ..Focus::default()
        },
        &mut w.out,
    );
    let steps = 10 + rng.below(70);
    (0..steps)
        .try_for_each(|_| w.step(&mut rng))
        .and_then(|()| w.finish(&mut rng))
}

fn env_number(name: &str) -> Option<u64> {
    let text = std::env::var(name).ok()?;
    let text = text.trim();
    match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

#[test]
fn once_every_input_key_is_up_every_output_key_is_up() {
    let cases = env_number("CABBIE_STUCK_CASES").map_or(FLOOR, |n| (n as usize).max(FLOOR));
    let base = env_number("CABBIE_STUCK_SEED").unwrap_or(DEFAULT_SEED);
    let configs = [the_config(), the_small_config()];
    let started = Instant::now();
    for case in 0..cases {
        let seed = Rng(base.wrapping_add(case as u64)).next();
        let quiet = catch_unwind(AssertUnwindSafe(|| run_case(&configs, seed, None)));
        if matches!(quiet, Ok(Ok(()))) {
            continue;
        }
        let mut log = Vec::new();
        let again = catch_unwind(AssertUnwindSafe(|| {
            run_case(&configs, seed, Some(&mut log))
        }));
        let result = again.unwrap_or_else(|_| Err("the engine panicked".into()));
        panic!(
            "stuck-key case {case} failed (CABBIE_STUCK_SEED={base:#x}, case seed {seed:#x}): {:?}\nops:\n  {}",
            result.err(),
            log.join("\n  ")
        );
    }
    // The case count and runtime, for `--nocapture` runs.
    #[allow(clippy::print_stderr)]
    {
        eprintln!(
            "stuck-key: {cases} cases from seed {base:#x} in {:?}",
            started.elapsed()
        );
    }
}

#[test]
fn the_reload_configs_differ_in_keymap_and_modmap_counts() {
    let (full, small) = (the_config(), the_small_config());
    assert!(small.keymaps().len() < full.keymaps().len());
    assert!(small.modmaps().len() < full.modmaps().len());
}

//! The forward search: every chord a keyboard can press, played on a
//! scratch engine set up like the live one, keeping what each one makes.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cabbie_config::{
    Context, Focus, InputCombo, KbType, Key, Mods, OutputChord, OutputMod, Reset, Role, Roles,
};

use super::keysyms;
use super::live::Live;
use super::rank::{Producer, Rank, Source};
use crate::engine::no_keyboard;
use crate::output::Output;
use crate::roles::{Base, mod_key, role_of};
use crate::trace::Decision;
use crate::{DeviceId, Engine, ManualClock};

const DEVICE: DeviceId = DeviceId(1);

/// The roles a chord is built from, in the order of a chord's bits.
const ROLES: [Role; 4] = [Role::Cmd, Role::Option, Role::Ctrl, Role::Shift];

/// The raw modifiers a chord is built from where there are no roles, in
/// the same order as the roles their keys usually carry.
const RAW: [OutputMod; 4] = [
    OutputMod::Super,
    OutputMod::Alt,
    OutputMod::Ctrl,
    OutputMod::Shift,
];

/// How far the clock moves between chords: past every tap window, so no
/// chord reads as a second tap of the one before.
const APART: Duration = Duration::from_secs(3600);

/// A chord to play and how it is shown.
struct Candidate {
    /// What is held and tapped.
    play: InputCombo,
    /// What the answer says (the same, except in `remote`).
    shown: InputCombo,
    /// The bits of [`ROLES`] in `shown`.
    bits: u8,
}

/// Every chord that makes one of `wanted` for the app, best first.
pub(super) fn search(
    live: &Live,
    app_id: &str,
    wm_class: &str,
    wanted: &HashSet<OutputChord>,
) -> HashMap<OutputChord, Vec<Producer>> {
    let mut found: HashMap<OutputChord, Vec<Producer>> = HashMap::new();
    if wanted.is_empty() {
        return found;
    }
    let clock = Arc::new(ManualClock::new(Instant::now()));
    let mut engine = scratch(live, app_id, wm_class, clock.clone());
    let kbtype = engine.device_kbtype(DEVICE).expect("added by scratch");
    let keys = engine.reachable_keys(DEVICE);
    let mut out = Output::with_capacity(64);
    for c in candidates(engine.context(), kbtype, &keys) {
        clock.advance(APART);
        let Some((chord, source)) = play(&mut engine, &c.play, &mut out) else {
            continue;
        };
        let chord = OutputChord {
            key: keysyms::typed_as(chord.key),
            ..chord
        };
        if !wanted.contains(&chord) {
            continue;
        }
        let rank = Rank {
            without_cmd: !c.shown.roles.contains(Role::Cmd),
            modifiers: c.shown.roles.len(),
            general_remap: c.shown.key != chord.key
                && match source {
                    Source::Keymap(i) => {
                        let when = live.config.keymaps()[i].when();
                        !when.names_app() && !when.names_environment()
                    }
                    Source::Defaults => true,
                },
            source,
            roles: c.bits,
            key: c.shown.key,
        };
        found.entry(chord).or_default().push(Producer {
            chord: c.shown,
            rank,
        });
    }
    for producers in found.values_mut() {
        drop_inert(producers);
        producers.sort_by_key(|p| p.rank);
    }
    found
}

/// Leaves out every chord whose modifiers include all of another
/// chord's on the same key, both making the same output: its extra
/// modifiers do nothing there. In a terminal Cmd and Ctrl both send Ctrl,
/// so Cmd-Ctrl-W makes what Ctrl-W makes and is not offered for it.
fn drop_inert(producers: &mut Vec<Producer>) {
    let all: Vec<(Key, u8)> = producers
        .iter()
        .map(|p| (p.rank.key, p.rank.roles))
        .collect();
    producers.retain(|p| {
        let (key, bits) = (p.rank.key, p.rank.roles);
        !all.iter()
            .any(|&(k, b)| k == key && b != bits && b & bits == b)
    });
}

/// An engine set up as `live` is, with `app_id` and `wm_class` focused
/// (and an empty title), tracing its decisions.
fn scratch(live: &Live, app_id: &str, wm_class: &str, clock: Arc<ManualClock>) -> Engine {
    let config = Arc::clone(&live.config);
    let mut engine = Engine::new(Arc::clone(&config), clock);
    engine.set_toggles(live.features, live.settings);
    engine.set_environment(live.env.clone());
    engine.set_lock_state(live.numlock, live.capslock);
    engine.set_ibus_running(live.ibus);
    engine.add_device(DEVICE, live.keyboard.clone().unwrap_or_else(no_keyboard));
    let focus = Focus {
        app_id: app_id.to_owned(),
        wm_class: wm_class.to_owned(),
        title: String::new(),
    };
    engine.set_focus(focus, &mut Output::default());
    let same_app = wm_class == live.focus_wm_class;
    for (id, decl) in config.states().iter() {
        let resets = decl.reset() == Some(Reset::AppChange);
        if let Some(value) = live.state.get(id.index())
            && (same_app || !resets)
        {
            // A value of the wrong kind (a `Live` for another config) keeps
            // the default.
            let _ = engine.set_state(id, value.clone());
        }
    }
    engine.set_trace(true);
    engine
}

/// The chords to try, in a fixed order: each set of held modifiers (by
/// its bits, lowest first), then each key in code order. With roles
/// (`gui`, `terminal`) they are role chords; in `remote`, where modifier
/// keys pass through as themselves, raw chords, shown with the role each
/// raw key carries in GUI apps on this keyboard type (`RawSuper` is `Cmd`
/// on an Apple keyboard). A raw modifier whose key carries no role there
/// is never shown, so its chords are left out.
fn candidates(context: Context, kbtype: KbType, keys: &[Key]) -> Vec<Candidate> {
    let mut out = Vec::with_capacity(16 * keys.len());
    for bits in 0u8..16 {
        let held = |i: usize| bits & (1 << i) != 0;
        let (play, shown) = if context == Context::Remote {
            let mut raw = Mods::EMPTY;
            let mut shown = Roles::EMPTY;
            let mut nameable = true;
            for m in (0..RAW.len()).filter(|&i| held(i)).map(|i| RAW[i]) {
                raw.insert(m);
                match role_of(kbtype, Context::Gui, false, mod_key(m)) {
                    Some(a) => {
                        shown.insert(Base::role(a.base, None));
                    }
                    None => nameable = false,
                }
            }
            if !nameable {
                continue;
            }
            ((Roles::EMPTY, raw), shown)
        } else {
            let roles: Roles = ROLES
                .iter()
                .enumerate()
                .filter(|&(i, _)| held(i))
                .map(|(_, &r)| r)
                .collect();
            ((roles, Mods::EMPTY), roles)
        };
        let shown_bits = ROLES
            .iter()
            .enumerate()
            .filter(|(_, r)| shown.contains(**r))
            .fold(0u8, |b, (i, _)| b | 1 << i);
        for &key in keys {
            out.push(Candidate {
                play: InputCombo {
                    roles: play.0,
                    raw: play.1,
                    key,
                },
                shown: InputCombo {
                    roles: shown,
                    raw: Mods::EMPTY,
                    key,
                },
                bits: shown_bits,
            });
        }
    }
    out
}

/// Plays `combo` once, as `cabbie test` does, and returns the one chord
/// it makes and where it came from: `None` when it makes anything else
/// (no output, several chords, a modifier tapped alone, a pause, an
/// effect, a repeat) or leaves an output key down. State the chord's
/// action sets is put back afterwards, so every chord starts from the
/// live state.
fn play(
    engine: &mut Engine,
    combo: &InputCombo,
    out: &mut Output,
) -> Option<(OutputChord, Source)> {
    let before = engine.state().to_vec();
    out.clear();
    engine.hold_combo(combo, out);
    engine.tap_after_modmaps(DEVICE, combo.key, out);
    engine.flush(out);
    engine.release_combo(combo, out);
    let trace = engine.take_trace();
    let stuck = engine.output_down().next().is_some();
    if stuck {
        engine.release_all(&mut Output::default());
    }
    if engine.state() != before.as_slice() {
        let config = Arc::clone(engine.config());
        for (id, _) in config.states().iter() {
            let _ = engine.set_state(id, before[id.index()].clone());
        }
    }
    if stuck {
        return None;
    }
    let tokens = crate::probe::chords(out.events());
    let [token] = tokens.as_slice() else {
        return None;
    };
    let chord: OutputChord = token.parse().ok()?;
    let source = trace
        .iter()
        .find_map(|d| match d {
            Decision::Keymap { keymap, .. } | Decision::Multitap { keymap, .. } => {
                Some(Source::Keymap(*keymap))
            }
            _ => None,
        })
        .unwrap_or(Source::Defaults);
    Some((chord, source))
}

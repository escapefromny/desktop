//! The `cabbie test` report format (`docs/cabbie-test.md`).

use std::fmt;

use cabbie_config::{Config, Key, ModTarget, Mods, OutputChord, StateValue};

use super::{Line, Report, Step, StepReport};
use crate::output::{Effect, KeyValue, OutEvent, Source};
use crate::roles::{is_modifier, output_mod};
use crate::trace::Decision;

/// The first line of every report; the number changes when the format does.
pub const HEADER: &str = "cabbie-test 1";

pub(super) fn step_text(step: &Step) -> String {
    match step {
        Step::Combo(c) => c.to_string(),
        Step::Keys(keys) => {
            let names: Vec<&str> = keys.iter().map(|k| k.name()).collect();
            format!("{}{}", super::KEYS_PREFIX, names.join("+"))
        }
    }
}

fn target_text(t: ModTarget) -> String {
    match t {
        ModTarget::Key(k) => k.to_string(),
        ModTarget::Role(r) => format!("role {r}"),
        ModTarget::Raw(k) => format!("raw {k}"),
    }
}

/// Resolves recorded decisions against the config.
pub(super) fn lines(config: &Config, trace: Vec<Decision>) -> Vec<Line> {
    let keymap = |i: usize| {
        let k = &config.keymaps()[i];
        format!("{} {:?}", k.origin(), k.name())
    };
    trace
        .into_iter()
        .map(|decision| {
            let (source, action) = match &decision {
                Decision::Modmap { modmap, .. } => {
                    let m = &config.modmaps()[*modmap];
                    (Some(format!("{} {:?}", m.origin(), m.name())), None)
                }
                Decision::Keymap { keymap: i, combo }
                | Decision::Multitap {
                    keymap: i, combo, ..
                } => {
                    let action = config.keymaps()[*i].get(combo).map(|a| {
                        let a = match (&decision, a) {
                            (
                                Decision::Multitap { taps, .. },
                                cabbie_config::Action::Multitap(items),
                            ) => crate::multitap_action(items, *taps),
                            _ => a,
                        };
                        a.show(config.states()).to_string()
                    });
                    (Some(keymap(*i)), action)
                }
                Decision::Defaults { .. } => (None, None),
            };
            Line {
                decision,
                source,
                action,
            }
        })
        .collect()
}

/// The output as chords: each non-modifier key press with the modifiers
/// down at that moment, each modifier key pressed and released with no
/// key in between, and every pause and effect.
pub(super) fn output(events: &[OutEvent]) -> Vec<String> {
    let mut down: Vec<(Key, bool)> = Vec::new(); // (modifier, still alone)
    let mut tokens = Vec::new();
    let mods_down = |down: &[(Key, bool)], except: Option<Key>| -> Mods {
        down.iter()
            .filter(|(k, _)| Some(*k) != except)
            .filter_map(|&(k, _)| output_mod(k))
            .collect()
    };
    for e in events {
        match e {
            OutEvent::Key { key, value, .. } if is_modifier(*key) => match value {
                KeyValue::Press => down.push((*key, true)),
                KeyValue::Release => {
                    if let Some(i) = down.iter().position(|(k, _)| k == key) {
                        let (_, alone) = down.remove(i);
                        if alone {
                            let mods = mods_down(&down, None);
                            tokens.push(OutputChord { mods, key: *key }.to_string());
                        }
                    }
                }
                KeyValue::Repeat => {}
            },
            OutEvent::Key { key, value, .. } => match value {
                KeyValue::Press => {
                    for d in &mut down {
                        d.1 = false;
                    }
                    let mods = mods_down(&down, None);
                    tokens.push(OutputChord { mods, key: *key }.to_string());
                }
                KeyValue::Repeat => tokens.push(format!("repeat({key})")),
                KeyValue::Release => {}
            },
            OutEvent::Sleep(d) => tokens.push(format!("sleep({})", d.as_millis())),
            OutEvent::Effect(Effect::Exec(argv)) => tokens.push(format!("exec({argv:?})")),
            OutEvent::Effect(Effect::Notify(s)) => tokens.push(format!("notify({s:?})")),
            OutEvent::Effect(Effect::Builtin(b)) => tokens.push(format!("builtin({b})")),
            OutEvent::Effect(Effect::DiagnosticsDump) => tokens.push("diagnostics_dump".into()),
            OutEvent::Effect(Effect::EmergencyDisable) => tokens.push("emergency_disable".into()),
            OutEvent::Effect(Effect::UnicodeSkipped) => tokens.push("unicode_skipped".into()),
        }
    }
    tokens
}

/// Every key event: `+` press, `-` release, `=` repeat, then the key, then
/// `*` when it is synthetic (paced).
pub(super) fn events(events: &[OutEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            OutEvent::Key { key, value, source } => {
                let sign = match value {
                    KeyValue::Press => '+',
                    KeyValue::Release => '-',
                    KeyValue::Repeat => '=',
                };
                let star = if *source == Source::Synthetic {
                    "*"
                } else {
                    ""
                };
                Some(format!("{sign}{key}{star}"))
            }
            _ => None,
        })
        .collect()
}

fn list(f: &mut fmt::Formatter<'_>, name: &str, items: &[String]) -> fmt::Result {
    if items.is_empty() {
        writeln!(f, "  {name}: none")
    } else {
        writeln!(f, "  {name}: {}", items.join(", "))
    }
}

impl fmt::Display for StepReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "step: {}", self.step)?;
        for line in &self.lines {
            let src = line.source.as_deref().unwrap_or("");
            let act = line.action.as_deref().unwrap_or("");
            match &line.decision {
                Decision::Modmap { key, target, .. } => {
                    writeln!(f, "  modmap: {src}: {key} -> {}", target_text(*target))?
                }
                Decision::Keymap { combo, .. } => {
                    writeln!(f, "  keymap: {src}: \"{combo}\" = {act}")?
                }
                Decision::Multitap { combo, taps, .. } => {
                    writeln!(f, "  multitap: {src}: \"{combo}\" taps {taps} = {act}")?
                }
                Decision::Defaults { combo } => writeln!(f, "  defaults: {combo}")?,
            }
        }
        list(f, "output", &self.output)?;
        list(f, "events", &self.events)?;
        if !self.stuck.is_empty() {
            let names: Vec<String> = self.stuck.iter().map(|k| k.to_string()).collect();
            list(f, "stuck", &names)?;
        }
        Ok(())
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{HEADER}")?;
        writeln!(f, "context: {}", self.context)?;
        writeln!(f, "kbtype: {}", self.kbtype)?;
        for s in &self.steps {
            write!(f, "{s}")?;
        }
        for (name, value) in &self.state {
            match value {
                StateValue::Bool(b) => writeln!(f, "state: {name} = {b}")?,
                StateValue::Str(s) => writeln!(f, "state: {name} = {s:?}")?,
            }
        }
        Ok(())
    }
}

//! Output pacing: engine output in, steps for the writer out.
//!
//! The engine's scheduler ([`cabbie_core::pacing`]) does the throttle
//! (keys.md, Output). [`Step`] is its step with the effects only the
//! daemon can carry out split off as [`Step::Daemon`], so the writer
//! handles them itself instead of passing them to the [`Effects`]
//! handler.
//!
//! [`Effects`]: crate::daemon::Effects

use std::time::Duration;

use cabbie_config::{Builtin, Key, Throttle};
use cabbie_core::pacing;
use cabbie_core::{Effect, KeyValue, OutEvent};

use crate::daemon::DaemonEffect;

/// One thing the writer does, in order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// Sleep before the next step.
    Wait(Duration),
    /// Write the key event and a `SYN_REPORT`.
    Key { key: Key, value: KeyValue },
    /// Hand an engine effect to the effects handler.
    Effect(Effect),
    /// Something only the daemon itself can do.
    Daemon(DaemonEffect),
}

impl From<pacing::Step> for Step {
    fn from(step: pacing::Step) -> Step {
        match step {
            pacing::Step::Wait(d) => Step::Wait(d),
            pacing::Step::Key { key, value } => Step::Key { key, value },
            pacing::Step::Effect(Effect::EmergencyDisable) => {
                Step::Daemon(DaemonEffect::EmergencyRelease)
            }
            pacing::Step::Effect(Effect::DiagnosticsDump) => {
                Step::Daemon(DaemonEffect::DiagnosticsDump)
            }
            pacing::Step::Effect(Effect::Builtin(Builtin::ToggleEnabled)) => {
                Step::Daemon(DaemonEffect::ToggleEnabled)
            }
            pacing::Step::Effect(effect) => Step::Effect(effect),
        }
    }
}

/// Schedules `events` by `throttle` into `scratch`, which is cleared
/// first and keeps its allocation, and returns the steps in order.
pub fn schedule<'a>(
    events: &[OutEvent],
    throttle: Throttle,
    scratch: &'a mut Vec<pacing::Step>,
) -> impl Iterator<Item = Step> + 'a {
    scratch.clear();
    pacing::schedule(events, throttle, scratch);
    scratch.drain(..).map(Step::from)
}

#[cfg(test)]
mod tests {
    use cabbie_core::Source;

    use super::*;

    fn steps(events: &[OutEvent], throttle: Throttle) -> Vec<Step> {
        let mut scratch = Vec::new();
        schedule(events, throttle, &mut scratch).collect()
    }

    fn key(key: Key, value: KeyValue, source: Source) -> OutEvent {
        OutEvent::Key { key, value, source }
    }

    #[test]
    fn passthrough_is_written_at_once() {
        let e = key(Key::ESC, KeyValue::Press, Source::Passthrough);
        assert_eq!(
            steps(&[e], Throttle::default()),
            [Step::Key {
                key: Key::ESC,
                value: KeyValue::Press
            }]
        );
    }

    #[test]
    fn synthetic_keys_get_the_engine_throttle_around_them() {
        let e = |value| key(Key::ESC, value, Source::Synthetic);
        let k = |value| Step::Key {
            key: Key::ESC,
            value,
        };
        assert_eq!(
            steps(
                &[e(KeyValue::Press), e(KeyValue::Release)],
                Throttle::default()
            ),
            [
                Step::Wait(Duration::from_millis(9)),
                k(KeyValue::Press),
                Step::Wait(Duration::from_millis(22)),
                k(KeyValue::Release),
                Step::Wait(Duration::from_millis(13)),
            ]
        );
    }

    #[test]
    fn a_zero_throttle_still_leaves_a_millisecond() {
        let zero = super::super::tests::zero_throttle();
        let e = key(Key::ESC, KeyValue::Press, Source::Synthetic);
        assert_eq!(
            steps(&[e], zero),
            [
                Step::Wait(pacing::MIN_GAP),
                Step::Key {
                    key: Key::ESC,
                    value: KeyValue::Press
                },
                Step::Wait(pacing::MIN_GAP),
            ]
        );
    }

    #[test]
    fn sleeps_and_handler_effects_pass_through() {
        let d = Duration::from_millis(40);
        let effects = [
            Effect::Notify("hi".into()),
            Effect::Exec(vec!["true".into()]),
            Effect::Builtin(Builtin::Diagnostics),
            Effect::Builtin(Builtin::LogContext),
            Effect::Builtin(Builtin::ToggleForcedNumpad),
            Effect::UnicodeSkipped,
        ];
        for e in effects {
            let events = [OutEvent::Sleep(d), OutEvent::Effect(e.clone())];
            assert_eq!(
                steps(&events, Throttle::default()),
                [Step::Wait(d), Step::Effect(e)]
            );
        }
    }

    #[test]
    fn the_daemons_own_effects_are_split_off() {
        for (effect, own) in [
            (Effect::EmergencyDisable, DaemonEffect::EmergencyRelease),
            (Effect::DiagnosticsDump, DaemonEffect::DiagnosticsDump),
            (
                Effect::Builtin(Builtin::ToggleEnabled),
                DaemonEffect::ToggleEnabled,
            ),
        ] {
            let events = [OutEvent::Effect(effect)];
            assert_eq!(steps(&events, Throttle::default()), [Step::Daemon(own)]);
        }
    }

    #[test]
    fn the_emergency_release_comes_after_the_releases_it_follows() {
        let events = [
            key(Key::LEFTCTRL, KeyValue::Release, Source::Passthrough),
            OutEvent::Effect(Effect::EmergencyDisable),
        ];
        assert_eq!(
            steps(&events, Throttle::default()),
            [
                Step::Key {
                    key: Key::LEFTCTRL,
                    value: KeyValue::Release
                },
                Step::Daemon(DaemonEffect::EmergencyRelease),
            ]
        );
    }

    #[test]
    fn the_scratch_buffer_is_cleared_and_reused() {
        let mut scratch = vec![pacing::Step::Wait(Duration::from_secs(1))];
        let e = key(Key::ESC, KeyValue::Press, Source::Passthrough);
        let got: Vec<Step> = schedule(&[e], Throttle::default(), &mut scratch).collect();
        assert_eq!(got.len(), 1);
        assert!(scratch.is_empty());
        assert!(scratch.capacity() >= 1);
    }
}

//! Timeouts with per-app overrides, and output throttle pacing
//! (keys.md, Features and settings).

use std::time::Duration;

use crate::condition::Condition;

/// One value for each timeout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TimeoutValues {
    /// How long a role key's press is held back (keys.md, Modifier suspend).
    pub suspend: Duration,
    /// When an undecided multipurpose key resolves to its hold identity.
    pub multipurpose: Duration,
    /// The window in which taps count toward a multitap.
    pub tap_interval: Duration,
    /// The shortest gap between taps that counts as a new tap.
    pub min_tap_delay: Duration,
    /// How long after pointer activity a modifier is emitted at once.
    pub pointer_recency: Duration,
}

impl Default for TimeoutValues {
    /// The global defaults.
    fn default() -> Self {
        TimeoutValues {
            suspend: Duration::ZERO,
            multipurpose: Duration::from_secs(1),
            tap_interval: Duration::from_millis(250),
            min_tap_delay: Duration::from_millis(70),
            pointer_recency: Duration::from_millis(500),
        }
    }
}

/// The name, config key and allowed range in milliseconds of each timeout.
pub(crate) const TIMEOUTS: [(&str, &str, u64, u64); 5] = [
    ("suspend", "suspend_ms", 0, 10_000),
    ("multipurpose", "multipurpose_ms", 50, 10_000),
    ("tap_interval", "tap_interval_ms", 150, 1_500),
    ("min_tap_delay", "min_tap_delay_ms", 50, 500),
    ("pointer_recency", "pointer_recency_ms", 0, 10_000),
];

impl TimeoutValues {
    /// The timeouts in [`TIMEOUTS`] order.
    pub(crate) fn slots(&mut self) -> [&mut Duration; 5] {
        [
            &mut self.suspend,
            &mut self.multipurpose,
            &mut self.tap_interval,
            &mut self.min_tap_delay,
            &mut self.pointer_recency,
        ]
    }
}

/// Some timeouts for the apps a condition matches.
#[derive(Debug)]
pub struct TimeoutOverride {
    pub(crate) when: Condition,
    /// In [`TIMEOUTS`] order; `None` leaves that timeout alone.
    pub(crate) values: [Option<Duration>; 5],
}

impl TimeoutOverride {
    /// Which apps the override is for.
    pub fn when(&self) -> &Condition {
        &self.when
    }
}

/// The global timeouts and the per-app overrides, in file order.
#[derive(Debug, Default)]
pub struct Timeouts {
    pub(crate) global: TimeoutValues,
    pub(crate) overrides: Vec<TimeoutOverride>,
}

impl Timeouts {
    /// The global values.
    pub fn global(&self) -> TimeoutValues {
        self.global
    }

    /// The overrides, in file order.
    pub fn overrides(&self) -> &[TimeoutOverride] {
        &self.overrides
    }

    /// The values in effect: for each timeout separately, the first matching
    /// override that sets it wins, else the global value. `matches` is called
    /// at most once per override.
    pub fn resolve(&self, mut matches: impl FnMut(&Condition) -> bool) -> TimeoutValues {
        self.resolve_indexed(|_, cond| matches(cond))
    }

    /// As [`Timeouts::resolve`], but `matches` is also given the override's
    /// position in [`Timeouts::overrides`].
    pub fn resolve_indexed(
        &self,
        mut matches: impl FnMut(usize, &Condition) -> bool,
    ) -> TimeoutValues {
        let mut values = self.global;
        let mut decided = [false; 5];
        for (i, o) in self.overrides.iter().enumerate() {
            let wanted = o
                .values
                .iter()
                .zip(decided)
                .any(|(v, done)| v.is_some() && !done);
            if !wanted || !matches(i, &o.when) {
                continue;
            }
            for ((slot, value), done) in values.slots().into_iter().zip(o.values).zip(&mut decided)
            {
                if let (Some(v), false) = (value, *done) {
                    *slot = v;
                    *done = true;
                }
            }
        }
        values
    }
}

/// Pacing for synthetic output events (keys.md, Output).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Throttle {
    pub(crate) pre: Duration,
    pub(crate) post: Duration,
}

impl Throttle {
    /// The largest `pre_ms` or `post_ms`.
    pub const MAX_MS: u64 = 150;

    /// Added before every synthetic key event.
    pub fn pre(&self) -> Duration {
        self.pre
    }

    /// Added after every synthetic key event.
    pub fn post(&self) -> Duration {
        self.post
    }
}

impl Default for Throttle {
    /// 8 ms before, 12 ms after.
    fn default() -> Self {
        Throttle {
            pre: Duration::from_millis(8),
            post: Duration::from_millis(12),
        }
    }
}

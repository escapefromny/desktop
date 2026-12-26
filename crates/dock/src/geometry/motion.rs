//! Motion over time: the enter and leave ramp (`ramp.ts`) and the opening
//! bounce (`bounce.ts`), with the numbers of `tuning.ts`.

/// Enter and leave (`RAMP_DURATION`).
pub const RAMP_MS: f64 = 80.0;
/// A hop's height over the icon's (`BOUNCE_HEIGHT_RATIO`).
pub const BOUNCE_RATIO: f64 = 0.5;
/// One hop (`BOUNCE_PERIOD`).
pub const BOUNCE_MS: f64 = 600.0;
/// The longest bounce (`BOUNCE_MAX_DURATION`), rounded down to whole hops.
pub const BOUNCE_CAP_MS: f64 = 10_000.0;

/// The enter and leave ramp: linear progress with easeInOutQuad on top, so
/// turning round half way carries on from the same place.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    from: f64,
    since: f64,
    target: f64,
}

impl Ramp {
    fn progress(&self, now: f64) -> f64 {
        let moved = (now - self.since).max(0.0) / RAMP_MS;
        if self.target == 1.0 {
            (self.from + moved).min(1.0)
        } else {
            (self.from - moved).max(0.0)
        }
    }

    /// Where it is heading: 1 (magnified) or 0.
    pub fn target(&self) -> f64 {
        self.target
    }

    /// `m` at `now`.
    pub fn value(&self, now: f64) -> f64 {
        let u = self.progress(now);
        if u < 0.5 {
            2.0 * u * u
        } else {
            1.0 - (-2.0 * u + 2.0).powi(2) / 2.0
        }
    }

    pub fn done(&self, now: f64) -> bool {
        self.progress(now) == self.target
    }

    /// Heads for `target` (1 or 0) from wherever it is at `now`.
    pub fn head(&mut self, target: f64, now: f64) {
        if target != self.target {
            (self.from, self.since, self.target) = (self.progress(now), now, target);
        }
    }

    /// Jumps to rest at once.
    pub fn rest(&mut self, now: f64) {
        (self.from, self.since, self.target) = (0.0, now, 0.0);
    }
}

/// When a bounce ends, ms after its start: at the cap in whole hops, or
/// where the hop under way at `stop` (ms after the start) lands.
pub fn bounce_end(stop: Option<f64>) -> f64 {
    let cap = (BOUNCE_CAP_MS / BOUNCE_MS).floor() * BOUNCE_MS;
    stop.map_or(cap, |s| {
        ((s.max(0.0) / BOUNCE_MS).ceil() * BOUNCE_MS).min(cap)
    })
}

/// A bouncing icon's lift, 0 to 1, `elapsed` ms into the bounce.
pub fn hop(elapsed: f64) -> f64 {
    let p = (elapsed.max(0.0) % BOUNCE_MS) / BOUNCE_MS;
    4.0 * p * (1.0 - p)
}

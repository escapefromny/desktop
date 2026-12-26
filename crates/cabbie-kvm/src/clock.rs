//! The injected clock behind the 8-hour staleness rule.

use std::fmt::Debug;
use std::time::SystemTime;

/// A source of the current time.
pub trait Clock: Debug + Send + Sync {
    fn now(&self) -> SystemTime;
}

/// The system's real-time clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

#[cfg(test)]
pub use fixed::FixedClock;

#[cfg(test)]
mod fixed {
    use std::sync::Mutex;
    use std::time::SystemTime;

    /// A clock that stays where the test puts it.
    #[derive(Debug)]
    pub struct FixedClock(Mutex<SystemTime>);

    impl FixedClock {
        pub fn at(rfc3339: &str) -> Self {
            let ts: jiff::Timestamp = rfc3339.parse().unwrap();
            FixedClock(Mutex::new(SystemTime::from(ts)))
        }

        pub fn set(&self, rfc3339: &str) {
            let ts: jiff::Timestamp = rfc3339.parse().unwrap();
            *self.0.lock().unwrap() = SystemTime::from(ts);
        }
    }

    impl super::Clock for FixedClock {
        fn now(&self) -> SystemTime {
            *self.0.lock().unwrap()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_clock_is_close_to_now() {
        let a = SystemTime::now();
        let b = SystemClock.now();
        assert!(b >= a);
    }

    #[test]
    fn fixed_clock_holds_and_moves() {
        let c = FixedClock::at("2026-11-26T20:00:00Z");
        let t0 = c.now();
        assert_eq!(c.now(), t0);
        c.set("2026-11-26T21:00:00Z");
        assert_eq!(c.now().duration_since(t0).unwrap().as_secs(), 3600);
    }
}

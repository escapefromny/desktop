//! The engine's source of time.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A monotonic time source.
///
/// The engine reads time only through this trait. Production code uses
/// [`SystemClock`]; tests use [`ManualClock`] and advance it explicitly.
pub trait Clock: Send + Sync {
    /// Returns the current monotonic instant.
    fn now(&self) -> Instant;
}

/// The real monotonic clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// A clock that only moves when told to.
#[derive(Debug)]
pub struct ManualClock {
    now: Mutex<Instant>,
}

impl ManualClock {
    /// Creates a clock frozen at `start`.
    pub fn new(start: Instant) -> Self {
        Self {
            now: Mutex::new(start),
        }
    }

    /// Moves the clock forward by `by`.
    ///
    /// # Panics
    ///
    /// Panics if the resulting instant is not representable.
    pub fn advance(&self, by: Duration) {
        let mut now = self.lock();
        *now = now
            .checked_add(by)
            .expect("ManualClock advanced past the representable range");
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Instant> {
        // An Instant is always valid, so a poisoned lock still holds a usable value.
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        *self.lock()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn system_clock_is_monotonic() {
        let clock = SystemClock;
        let a = clock.now();
        let b = clock.now();
        assert!(b >= a);
    }

    #[test]
    fn manual_clock_starts_where_told_and_stays_put() {
        let start = Instant::now();
        let clock = ManualClock::new(start);
        assert_eq!(clock.now(), start);
        assert_eq!(clock.now(), start);
    }

    #[test]
    fn manual_clock_advances_exactly() {
        let start = Instant::now();
        let clock = ManualClock::new(start);
        clock.advance(Duration::from_millis(8));
        assert_eq!(clock.now(), start + Duration::from_millis(8));
        clock.advance(Duration::from_millis(12));
        assert_eq!(clock.now(), start + Duration::from_millis(20));
    }

    #[test]
    fn manual_clock_zero_advance_is_noop() {
        let start = Instant::now();
        let clock = ManualClock::new(start);
        clock.advance(Duration::ZERO);
        assert_eq!(clock.now(), start);
    }

    #[test]
    #[should_panic(expected = "representable range")]
    fn manual_clock_overflow_panics() {
        let clock = ManualClock::new(Instant::now());
        clock.advance(Duration::MAX);
    }

    #[test]
    fn manual_clock_survives_poisoned_lock() {
        let start = Instant::now();
        let clock = Arc::new(ManualClock::new(start));
        let poisoner = Arc::clone(&clock);
        let result = thread::spawn(move || {
            let _guard = poisoner.now.lock().unwrap();
            panic!("poison the lock");
        })
        .join();
        assert!(result.is_err());
        assert!(clock.now.is_poisoned());
        clock.advance(Duration::from_millis(1));
        assert_eq!(clock.now(), start + Duration::from_millis(1));
    }

    #[test]
    fn clock_is_usable_as_shared_trait_object_across_threads() {
        let start = Instant::now();
        let manual = Arc::new(ManualClock::new(start));
        let shared: Arc<dyn Clock> = manual.clone();
        let seen = thread::spawn(move || shared.now()).join().unwrap();
        assert_eq!(seen, start);
        manual.advance(Duration::from_secs(1));
        assert_eq!(manual.now(), start + Duration::from_secs(1));
    }
}

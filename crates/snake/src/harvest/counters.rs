//! Work counters for the bound tests: each adds to a thread-local total
//! in test builds and does nothing otherwise.

#[cfg(test)]
thread_local! {
    /// Words walked by [`super::gvdb::Gvdb::open`] on this thread (tests only).
    pub static WALKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn walked(_n: usize) {
    #[cfg(test)]
    WALKED.with(|w| w.set(w.get() + _n));
}

#[cfg(test)]
thread_local! {
    /// Bytes the inline scan has examined on this thread (tests only).
    pub static INLINE_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn work(_bytes: usize) {
    #[cfg(test)]
    INLINE_WORK.with(|w| w.set(w.get() + _bytes));
}

#[cfg(test)]
thread_local! {
    /// Bytes [`super::gresource::decode_value`] has produced (copied or
    /// inflated) on this thread, kept or not (tests only).
    pub static DECODED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn decoded(_bytes: usize) {
    #[cfg(test)]
    DECODED.with(|w| w.set(w.get() + _bytes));
}

#[cfg(test)]
thread_local! {
    /// Full-key bytes [`super::gvdb::Gvdb`] has built on this thread (tests only).
    pub static NAMED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn named(_bytes: usize) {
    #[cfg(test)]
    NAMED.with(|w| w.set(w.get() + _bytes));
}

//! [`Gvdb`]'s lookup API for later items and the tests: the scan lists
//! entries with [`Gvdb::entries_within`] instead.

use super::{djb_hash, Gvdb, MAX_ENTRIES};

impl<'a> Gvdb<'a> {
    /// Full keys (values, lists and tables), in table order, at most
    /// [`MAX_ENTRIES`].
    #[allow(dead_code)] // API for later items (and the tests)
    pub fn names(&self) -> Vec<String> {
        (0..self.items.len()).filter_map(|i| self.full_key(i)).take(MAX_ENTRIES).collect()
    }

    /// Look up a value entry by full key through the hash buckets.
    #[allow(dead_code)] // API for later items (and the tests); the scan lists instead.
    pub fn lookup(&self, key: &str) -> Option<&'a [u8]> {
        if self.buckets.is_empty() {
            return None;
        }
        let hash = djb_hash(key);
        let b = hash as usize % self.buckets.len();
        let first = self.buckets[b] as usize;
        let last = match self.buckets.get(b + 1) {
            Some(n) => (*n as usize).min(self.items.len()),
            None => self.items.len(),
        };
        (first..last.max(first)).find_map(|i| {
            let item = self.items.get(i)?;
            if item.hash == hash && item.kind == b'v' && self.full_key(i).as_deref() == Some(key) {
                Some(&self.data[item.value.0..item.value.1])
            } else {
                None
            }
        })
    }
}

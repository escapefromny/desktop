//! A small cache that forgets what it has not used for longest, so a
//! session of changing folders and thumbnails cannot grow it: so many
//! values, and so much memory held by the cache alone.
use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug)]
pub struct Cache<K, V> {
    map: HashMap<K, (V, u64)>,
    cap: usize,
    room: usize,
    alone: fn(&V) -> usize,
    tick: u64,
}

impl<K: Hash + Eq + Clone, V: Clone> Cache<K, V> {
    /// Keeps at most `cap` values, and of those that only the cache still
    /// holds, `room` bytes. `alone`: how many bytes would go with a value,
    /// 0 while something else holds it too.
    pub fn new(cap: usize, room: usize, alone: fn(&V) -> usize) -> Cache<K, V> {
        Cache {
            map: HashMap::new(),
            cap: cap.max(1),
            room,
            alone,
            tick: 0,
        }
    }

    /// The value for `key` if it is there and `fresh` says it still holds,
    /// else made with `make` and kept in its place.
    pub fn get_if(
        &mut self,
        key: K,
        fresh: impl FnOnce(&V) -> bool,
        make: impl FnOnce() -> V,
    ) -> V {
        self.tick += 1;
        if let Some((v, used)) = self.map.get_mut(&key)
            && fresh(v)
        {
            *used = self.tick;
            return v.clone();
        }
        let v = make();
        self.map.insert(key, (v.clone(), self.tick));
        while self.map.len() > self.cap && self.forget(|_| true) {}
        while self.spare() > self.room && self.forget(|bytes| bytes > 0) {}
        v
    }

    /// The bytes only the cache holds.
    pub fn spare(&self) -> usize {
        self.map.values().map(|(v, _)| (self.alone)(v)).sum()
    }

    /// Forgets what was used longest ago of the values whose [`alone`]
    /// bytes are `such`; false when there is none.
    ///
    /// [`alone`]: Cache::new
    fn forget(&mut self, such: impl Fn(usize) -> bool) -> bool {
        let those = self.map.iter().filter(|(_, (v, _))| such((self.alone)(v)));
        let oldest = those.min_by_key(|(_, (_, used))| *used);
        let Some(key) = oldest.map(|(k, _)| k.clone()) else {
            return false;
        };
        self.map.remove(&key).is_some()
    }

    /// The value for `key`, made with `make` when it is not there.
    pub fn get_or(&mut self, key: K, make: impl FnOnce() -> V) -> V {
        self.get_if(key, |_| true, make)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

//! A small cache that forgets what it has not used for longest, so a
//! session of changing folders and thumbnails cannot grow it.
use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug)]
pub struct Cache<K, V> {
    map: HashMap<K, (V, u64)>,
    cap: usize,
    tick: u64,
}

impl<K: Hash + Eq + Clone, V: Clone> Cache<K, V> {
    pub fn new(cap: usize) -> Cache<K, V> {
        Cache {
            map: HashMap::new(),
            cap: cap.max(1),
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
        if !self.map.contains_key(&key) && self.map.len() >= self.cap {
            let oldest = self.map.iter().min_by_key(|(_, (_, used))| *used);
            if let Some(k) = oldest.map(|(k, _)| k.clone()) {
                self.map.remove(&k);
            }
        }
        self.map.insert(key, (v.clone(), self.tick));
        v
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

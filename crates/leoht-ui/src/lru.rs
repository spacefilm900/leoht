//! A least-recently-used store capped by bytes, not by count (ADR-0010 section 4): the grid's
//! thumbnail textures. Entries outside the screen and its margin are the first to go because
//! every drawn tile is touched each frame. Plain data, so the cap is tested without a GPU.

use std::collections::HashMap;
use std::hash::Hash;

/// The cap the grid starts with: 128 MiB, about 500 tiles at 256 px or 130 at 512 px.
pub const TEXTURE_BUDGET_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug)]
struct Slot<V> {
    value: V,
    bytes: usize,
    used: u64,
}

/// The store.
#[derive(Debug)]
pub struct ByteLru<K, V> {
    budget: usize,
    total: usize,
    clock: u64,
    slots: HashMap<K, Slot<V>>,
}

impl<K: Hash + Eq + Clone, V> ByteLru<K, V> {
    /// An empty store that holds at most `budget` bytes.
    #[must_use]
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            total: 0,
            clock: 0,
            slots: HashMap::new(),
        }
    }

    /// Drops everything (a new library: nothing held belongs to it).
    pub fn clear(&mut self) {
        self.slots.clear();
        self.total = 0;
    }

    /// Bytes held now; never more than the budget after an insert returns.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.total
    }

    /// Entries held now.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// True if nothing is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The value for `key`, marked as just used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        self.clock += 1;
        let clock = self.clock;
        self.slots.get_mut(key).map(|slot| {
            slot.used = clock;
            &slot.value
        })
    }

    /// True if `key` is held (does not count as a use).
    #[must_use]
    pub fn contains(&self, key: &K) -> bool {
        self.slots.contains_key(key)
    }

    /// Stores `value` of `bytes` under `key`, then drops the least recently used entries until
    /// the total fits. An entry larger than the whole budget is not kept. Returns the keys
    /// dropped (so the caller can ask for them again if they come back into view).
    pub fn insert(&mut self, key: K, value: V, bytes: usize) -> Vec<K> {
        self.remove(&key);
        if bytes > self.budget {
            return vec![key];
        }
        self.clock += 1;
        self.total += bytes;
        self.slots.insert(
            key,
            Slot {
                value,
                bytes,
                used: self.clock,
            },
        );
        let mut dropped = Vec::new();
        while self.total > self.budget {
            let Some(oldest) = self
                .slots
                .iter()
                .min_by_key(|(_, s)| s.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.remove(&oldest);
            dropped.push(oldest);
        }
        dropped
    }

    /// Drops `key` if held.
    pub fn remove(&mut self, key: &K) {
        if let Some(slot) = self.slots.remove(key) {
            self.total -= slot.bytes;
        }
    }
}

impl<K: Hash + Eq + Clone, V> Default for ByteLru<K, V> {
    /// A store with the grid's budget, [`TEXTURE_BUDGET_BYTES`].
    fn default() -> Self {
        Self::new(TEXTURE_BUDGET_BYTES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_total_never_passes_the_budget() {
        let mut lru = ByteLru::new(1000);
        for i in 0..100 {
            lru.insert(i, (), 64);
            assert!(lru.bytes() <= 1000);
        }
        assert_eq!(lru.len(), 15);
    }

    #[test]
    fn the_least_recently_used_goes_first() {
        let mut lru = ByteLru::new(300);
        lru.insert("a", (), 100);
        lru.insert("b", (), 100);
        lru.insert("c", (), 100);
        assert!(lru.get(&"a").is_some());
        let dropped = lru.insert("d", (), 100);
        assert_eq!(dropped, vec!["b"]);
        assert!(lru.contains(&"a") && lru.contains(&"c") && lru.contains(&"d"));
    }

    #[test]
    fn replacing_a_key_counts_its_bytes_once() {
        let mut lru = ByteLru::new(300);
        lru.insert("a", 1, 100);
        lru.insert("a", 2, 150);
        assert_eq!(lru.bytes(), 150);
        assert_eq!(lru.get(&"a"), Some(&2));
    }

    #[test]
    fn something_bigger_than_the_budget_is_not_kept() {
        let mut lru = ByteLru::new(100);
        assert_eq!(lru.insert("huge", (), 101), vec!["huge"]);
        assert!(lru.is_empty());
        assert_eq!(lru.bytes(), 0);
    }

    #[test]
    fn the_real_budget_holds_hundreds_of_small_tiles() {
        let tile = 256 * 256 * 4;
        let mut lru = ByteLru::new(TEXTURE_BUDGET_BYTES);
        for i in 0..2000 {
            lru.insert(i, (), tile);
        }
        assert_eq!(lru.len(), TEXTURE_BUDGET_BYTES / tile);
        assert!(lru.bytes() <= TEXTURE_BUDGET_BYTES);
    }
}

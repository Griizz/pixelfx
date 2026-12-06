//! The sheet-set cache: one entry per (effect, look, variant), its pins, LRU order and VRAM bytes.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use crate::effect::BakeError;
use crate::look::CacheKey;
use crate::upload::SetId;

/// Where an entry's sheet set is.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Requested and not finished: `painted` sheet frames came back from the workers, `uploaded` of them went to
    /// the uploader.
    Baking { painted: usize, uploaded: usize },
    /// Every page of the finished sheet went to the uploader.
    Resident,
    /// A tombstone: never retried, never evicted, holds no bytes.
    Failed(BakeError),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub state: State,
    /// VRAM bytes of the finished sheet (0 until `Resident`).
    pub bytes: u64,
    /// Attachments whose current look this is, plus live plays on it. Bakes hold none.
    pub pins: u32,
    pub set: SetId,
    /// The cache clock at the last request, pin or unpin; eviction frees the smallest first.
    pub last_used: u64,
}

/// Entries by key. Pinned entries are never evicted; failed ones stay for the life of the cache.
#[derive(Debug, Default)]
pub struct Cache {
    map: HashMap<CacheKey, Entry>,
    clock: u64,
    resident_bytes: u64,
    pinned_bytes: u64,
    /// Hashes of evicted keys, to count rebakes after eviction.
    evicted: HashSet<u64>,
}

impl Cache {
    pub fn new() -> Cache {
        Cache::default()
    }

    pub fn get(&self, key: &CacheKey) -> Option<&Entry> {
        self.map.get(key)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// Adds a `Baking` entry for `key` (not in the cache) with no pins. Returns whether `key` was evicted before:
    /// this bake is a rebake after eviction.
    pub fn insert(&mut self, key: CacheKey, set: SetId) -> bool {
        debug_assert!(!self.map.contains_key(&key), "insert of a key in the cache");
        let rebake = self.evicted.remove(&hash(&key));
        let last_used = self.tick();
        self.map.insert(key, Entry { state: State::Baking { painted: 0, uploaded: 0 }, bytes: 0, pins: 0, set, last_used });
        rebake
    }

    /// Marks `key` used now.
    pub fn touch(&mut self, key: &CacheKey) {
        let now = self.tick();
        if let Some(e) = self.map.get_mut(key) {
            e.last_used = now;
        }
    }

    /// Adds a pin; false when `key` is not in the cache.
    pub fn pin(&mut self, key: &CacheKey) -> bool {
        let now = self.tick();
        let Some(e) = self.map.get_mut(key) else { return false };
        e.pins += 1;
        e.last_used = now;
        if e.pins == 1 && e.state == State::Resident {
            self.pinned_bytes += e.bytes;
        }
        true
    }

    /// Drops a pin. Returns true when this left a `Baking` entry without pins: the baker cancels that bake.
    pub fn unpin(&mut self, key: &CacheKey) -> bool {
        let now = self.tick();
        let Some(e) = self.map.get_mut(key) else { return false };
        if e.pins == 0 {
            return false;
        }
        e.pins -= 1;
        e.last_used = now;
        if e.pins > 0 {
            return false;
        }
        match e.state {
            State::Resident => {
                self.pinned_bytes -= e.bytes;
                false
            }
            State::Baking { .. } => true,
            State::Failed(_) => false,
        }
    }

    /// Records the progress of a `Baking` entry.
    pub fn progress(&mut self, key: &CacheKey, painted: usize, uploaded: usize) {
        if let Some(e) = self.map.get_mut(key)
            && let State::Baking { .. } = e.state
        {
            e.state = State::Baking { painted, uploaded };
        }
    }

    /// A `Baking` entry's sheet is complete and holds `bytes` of VRAM.
    pub fn resident(&mut self, key: &CacheKey, bytes: u64) {
        let Some(e) = self.map.get_mut(key) else { return };
        if !matches!(e.state, State::Baking { .. }) {
            return;
        }
        e.state = State::Resident;
        e.bytes = bytes;
        self.resident_bytes += bytes;
        if e.pins > 0 {
            self.pinned_bytes += bytes;
        }
    }

    /// Turns a `Baking` or `Resident` entry (whose textures the device refused) into a tombstone; its pins stay.
    pub fn fail(&mut self, key: &CacheKey, error: BakeError) {
        let Some(e) = self.map.get_mut(key) else { return };
        match e.state {
            State::Baking { .. } => {}
            State::Resident => {
                self.resident_bytes -= e.bytes;
                if e.pins > 0 {
                    self.pinned_bytes -= e.bytes;
                }
                e.bytes = 0;
            }
            State::Failed(_) => return,
        }
        e.state = State::Failed(error);
    }

    /// Removes a `Baking` entry (a cancelled bake). Resident and failed entries stay: they leave only by eviction,
    /// and tombstones never.
    pub fn remove(&mut self, key: &CacheKey) -> Option<Entry> {
        match self.map.get(key)?.state {
            State::Baking { .. } => self.map.remove(key),
            _ => None,
        }
    }

    /// Frees released resident entries, least recently used first, until resident bytes fit `budget_bytes` or
    /// none is left. Never touches pinned, baking or failed entries. Returns the freed sets in eviction order.
    pub fn evict_to(&mut self, budget_bytes: u64) -> Vec<SetId> {
        if self.resident_bytes <= budget_bytes {
            return Vec::new();
        }
        let mut released: Vec<(u64, &CacheKey)> = self
            .map
            .iter()
            .filter(|(_, e)| e.pins == 0 && e.state == State::Resident)
            .map(|(k, e)| (e.last_used, k))
            .collect();
        released.sort_unstable_by_key(|&(t, _)| t);
        let mut over = self.resident_bytes - budget_bytes;
        let mut gone = Vec::new();
        for (_, k) in released {
            if over == 0 {
                break;
            }
            let bytes = self.map[k].bytes;
            over = over.saturating_sub(bytes);
            gone.push(k.clone());
        }
        gone.into_iter()
            .map(|k| {
                let e = self.map.remove(&k).expect("an evicted key is in the cache");
                self.resident_bytes -= e.bytes;
                self.evicted.insert(hash(&k));
                e.set
            })
            .collect()
    }

    /// Bytes of every resident entry.
    pub fn resident_bytes(&self) -> u64 {
        self.resident_bytes
    }

    /// Bytes of pinned resident entries; may exceed the budget.
    pub fn pinned_bytes(&self) -> u64 {
        self.pinned_bytes
    }
}

fn hash(key: &CacheKey) -> u64 {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}

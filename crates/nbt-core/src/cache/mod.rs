//! Port de `Substrate.Core.LRUCache` + `Substrate.Core.ChunkCache` —
//! caché LRU de árboles NBT (chunks) por coordenadas.
//!
//! `LRUCache<TKey,TValue>`: capacidad finita; `Add` inserta y si excede la
//! capacidad evicts la entrada menos recientemente usada (seq counter).
//! `ChunkCache`: envuelve la LRU con clave `(x, z)` y valor `NbtTree`.

use std::collections::HashMap;
use std::hash::Hash;

use crate::tags::io::NbtTree;

/// Port de `Substrate.Core.LRUCache<TKey, TValue>`.
#[derive(Debug, Clone)]
pub struct LruCache<K, V> {
    capacity: usize,
    entries: HashMap<K, (V, u64)>,
    seq: u64,
}

impl<K, V> LruCache<K, V>
where
    K: Hash + Eq + Clone,
    V: Clone,
{
    /// `new LRUCache<TValue>(capacity)`.
    pub fn new(capacity: usize) -> Self {
        Self { capacity, entries: HashMap::new(), seq: 0 }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `Get(key)` — touch (marca como más reciente).
    pub fn get(&mut self, key: &K) -> Option<&V> {
        if let Some(entry) = self.entries.get_mut(key) {
            self.seq += 1;
            entry.1 = self.seq;
            Some(&entry.0)
        } else {
            None
        }
    }

    /// `Get(key)` clonado.
    pub fn get_owned(&mut self, key: &K) -> Option<V> {
        self.get(key).cloned()
    }

    /// `Add(key, value)` — inserta/actualiza; evicts el LRU si excede.
    pub fn put(&mut self, key: K, value: V) {
        self.seq += 1;
        self.entries.insert(key, (value, self.seq));
        if self.entries.len() > self.capacity {
            self.evict_lru();
        }
    }

    /// `Remove(key)`.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.entries.remove(key).map(|(v, _)| v)
    }

    /// `ContainsKey(key)`.
    pub fn contains(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Evicts la entrada con menor seq (menos recently used).
    fn evict_lru(&mut self) {
        if let Some(lru_key) = self
            .entries
            .iter()
            .min_by_key(|(_, (_, seq))| *seq)
            .map(|(k, _)| k.clone())
        {
            self.entries.remove(&lru_key);
        }
    }
}

/// Port de `Substrate.Core.ChunkCache` — LRU de `NbtTree` por `(x, z)`.
#[derive(Debug, Clone)]
pub struct ChunkCache {
    lru: LruCache<(i32, i32), NbtTree>,
}

impl ChunkCache {
    pub fn new(capacity: usize) -> Self {
        Self { lru: LruCache::new(capacity) }
    }

    /// `this[x, z]` get (touch).
    pub fn get(&mut self, x: i32, z: i32) -> Option<&NbtTree> {
        self.lru.get(&(x, z))
    }

    pub fn get_owned(&mut self, x: i32, z: i32) -> Option<NbtTree> {
        self.lru.get_owned(&(x, z))
    }

    /// `this[x, z]` set.
    pub fn put(&mut self, x: i32, z: i32, tree: NbtTree) {
        self.lru.put((x, z), tree);
    }

    pub fn remove(&mut self, x: i32, z: i32) -> Option<NbtTree> {
        self.lru.remove(&(x, z))
    }

    pub fn contains(&self, x: i32, z: i32) -> bool {
        self.lru.contains(&(x, z))
    }

    pub fn len(&self) -> usize {
        self.lru.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lru.is_empty()
    }

    pub fn clear(&mut self) {
        self.lru.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lru_evicts_least_recent() {
        let mut cache = LruCache::new(2);
        cache.put("a", 1);
        cache.put("b", 2);
        // touch "a" → "b" es el LRU
        assert_eq!(cache.get(&"a"), Some(&1));
        cache.put("c", 3);
        assert_eq!(cache.len(), 2);
        assert!(!cache.contains(&"b")); // "b" evicted
        assert!(cache.contains(&"a"));
        assert!(cache.contains(&"c"));
    }

    #[test]
    fn chunk_cache_round_trip() {
        let mut cache = ChunkCache::new(4);
        let mut root = crate::tags::node::TagNodeCompound::new();
        root.insert("x", crate::tags::node::TagNode::Int(1));
        cache.put(1, 2, NbtTree::with_root(root, "chunk.1.2"));
        assert!(cache.contains(1, 2));
        let tree = cache.get_owned(1, 2).unwrap();
        assert_eq!(tree.name(), "chunk.1.2");
        assert_eq!(tree.root().unwrap().get("x").unwrap().as_int(), Some(1));
        cache.remove(1, 2);
        assert!(cache.is_empty());
    }
}
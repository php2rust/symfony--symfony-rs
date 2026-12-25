//! The caches the extractors keep per class and property.
//!
//! Upstream: none

use std::sync::{Mutex, PoisonError};

use indexmap::IndexMap;

/// The size after which the oldest entries are dropped, so that many
/// unknown properties do not fill the memory.
const LIMIT: usize = 1000;
/// How many entries are dropped then.
const DROPPED: usize = 500;

/// A map in the order of insertion.
#[derive(Debug)]
pub(super) struct Cache<V>(Mutex<IndexMap<String, V>>);

impl<V> Default for Cache<V> {
    fn default() -> Self {
        Self(Mutex::new(IndexMap::new()))
    }
}

impl<V: Clone> Cache<V> {
    pub(super) fn get(&self, key: &str) -> Option<V> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .cloned()
    }

    pub(super) fn insert(&self, key: String, value: V) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.len() > LIMIT {
            entries.drain(..DROPPED);
        }
        entries.insert(key, value);
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).len()
    }
}

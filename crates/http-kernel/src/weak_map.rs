//! A `\WeakMap` keyed by objects behind a [`Handle`]: an entry goes away
//! with its object (dead entries are dropped at each write).
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Handle, WeakHandle};

/// `\WeakMap<T, V>`.
/// `\WeakMap` with the handles of an object as its keys.
pub struct WeakMap<T, V>(Mutex<Vec<(WeakHandle<T>, V)>>);

impl<T, V> Default for WeakMap<T, V> {
    fn default() -> Self {
        Self(Mutex::new(Vec::new()))
    }
}

impl<T, V: Clone> WeakMap<T, V> {
    fn entries(&self) -> MutexGuard<'_, Vec<(WeakHandle<T>, V)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$map[$key] ?? null`.
    pub fn get(&self, key: &Handle<T>) -> Option<V> {
        self.entries()
            .iter()
            .find(|(known, _)| known.is(key))
            .map(|(_, value)| value.clone())
    }

    /// `$map[$key] = $value`.
    pub fn set(&self, key: &Handle<T>, value: V) {
        let mut entries = self.entries();
        entries.retain(|(known, _)| !known.is(key) && known.upgrade().is_some());
        entries.push((key.downgrade(), value));
    }

    /// `$value = $map[$key] ?? null; unset($map[$key]);`
    pub fn take(&self, key: &Handle<T>) -> Option<V> {
        let mut entries = self.entries();
        let at = entries.iter().position(|(known, _)| known.is(key))?;
        Some(entries.remove(at).1)
    }

    /// The values, taken out of the map (`new \WeakMap()` in its place).
    pub fn drain(&self) -> Vec<V> {
        std::mem::take(&mut *self.entries())
            .into_iter()
            .map(|(_, value)| value)
            .collect()
    }
}

impl<T, V: Clone> WeakMap<T, Vec<V>> {
    /// `$map[$key] = [...$map[$key] ?? [], $value]`.
    pub fn push(&self, key: &Handle<T>, value: V) {
        let mut values = self.get(key).unwrap_or_default();
        values.push(value);
        self.set(key, values);
    }
}

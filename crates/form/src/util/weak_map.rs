//! PHP's `\WeakMap`: values by the identity of an object, for as long as
//! the object lives.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The entries by the address of the object. The weak reference keeps the
/// address from being used again while the entry is there.
type Entries<K, V> = HashMap<usize, (Weak<K>, V)>;

/// `\WeakMap<K, V>`.
pub(crate) struct WeakMap<K: ?Sized, V> {
    entries: Mutex<Entries<K, V>>,
}

impl<K: ?Sized, V> Default for WeakMap<K, V> {
    fn default() -> Self {
        Self {
            entries: Mutex::default(),
        }
    }
}

impl<K: ?Sized, V> std::fmt::Debug for WeakMap<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WeakMap").finish_non_exhaustive()
    }
}

/// `spl_object_id()` of a shared object.
fn address<K: ?Sized>(object: &Arc<K>) -> usize {
    Arc::as_ptr(object).cast::<()>().addr()
}

impl<K: ?Sized, V> WeakMap<K, V> {
    fn entries(&self) -> MutexGuard<'_, Entries<K, V>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$map[$object] = $value`. The entries of the objects that are gone
    /// are dropped.
    pub(crate) fn insert(&self, object: &Arc<K>, value: V) {
        let mut entries = self.entries();
        entries.retain(|_, (object, _)| object.strong_count() > 0);
        entries.insert(address(object), (Arc::downgrade(object), value));
    }

    /// `$map[$object] ?? null`, then `unset($map[$object])`.
    pub(crate) fn take(&self, object: &Arc<K>) -> Option<V> {
        self.entries()
            .remove(&address(object))
            .map(|(_, value)| value)
    }

    /// The value of `object`, read by `read`.
    pub(crate) fn read<T>(&self, object: &Arc<K>, read: impl FnOnce(&V) -> T) -> Option<T> {
        self.entries()
            .get(&address(object))
            .map(|(_, value)| read(value))
    }

    /// Whether `object` has a value.
    pub(crate) fn contains(&self, object: &Arc<K>) -> bool {
        self.entries().contains_key(&address(object))
    }

    /// Changes the value of `object`, when it has one.
    pub(crate) fn change(&self, object: &Arc<K>, change: impl FnOnce(&mut V)) {
        if let Some((_, value)) = self.entries().get_mut(&address(object)) {
            change(value);
        }
    }

    /// `$map = new \WeakMap()`.
    pub(crate) fn clear(&self) {
        self.entries().clear();
    }
}

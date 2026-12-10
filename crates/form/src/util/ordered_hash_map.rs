//! Port of Symfony\Component\Form\Util\OrderedHashMap.php and
//! OrderedHashMapIterator.php: a map that keeps its insertion order and
//! can be changed while it is iterated.
//!
//! The elements follow PHP's array key rules ([`Key`]); the order is kept
//! as the keys' strings, as upstream keeps it. `isset()` treats a `null`
//! element as absent ([`MapValue::is_null`]). Each iterator registers its
//! cursor with the map, so that an `unset()` before the cursor moves it
//! back; dropping an iterator is its `__destruct()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Util/OrderedHashMap.php Util/OrderedHashMapIterator.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpString, Thrown, Value};

/// An element of an [`OrderedHashMap`].
pub trait MapValue: Clone + Send {
    /// `null === $value`: `isset()` is false for it.
    fn is_null(&self) -> bool {
        false
    }
}

impl MapValue for Value {
    fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }
}

impl<T: ?Sized + Send + Sync> MapValue for Arc<T> {}

/// The state iterators share with the map (PHP passes it by reference).
#[derive(Debug)]
struct State<V> {
    /// `$elements`: in PHP's array order.
    elements: Vec<(Key, V)>,
    /// The array's next free integer key (`None` before any integer key).
    next_index: Option<i64>,
    /// `$orderedKeys`.
    ordered_keys: Vec<PhpString>,
    /// `$managedCursors`.
    managed_cursors: Vec<Arc<AtomicI64>>,
}

impl<V> State<V> {
    fn position(&self, key: &Key) -> Option<usize> {
        self.elements.iter().position(|(k, _)| k == key)
    }

    fn get(&self, key: &Key) -> Option<&V> {
        self.elements.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `$this->elements[$key] = $value`.
    fn insert(&mut self, key: Key, value: V) {
        if let Key::Int(i) = key
            && self.next_index.is_none_or(|next| i >= next)
        {
            self.next_index = Some(i.saturating_add(1));
        }
        match self.position(&key) {
            Some(position) => self.elements[position].1 = value,
            None => self.elements.push((key, value)),
        }
    }
}

/// `OrderedHashMap`.
#[derive(Debug)]
pub struct OrderedHashMap<V> {
    state: Arc<Mutex<State<V>>>,
}

impl<V: MapValue> Default for OrderedHashMap<V> {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl<V: MapValue> OrderedHashMap<V> {
    /// `new OrderedHashMap($elements)`.
    pub fn new(elements: Vec<(Key, V)>) -> Self {
        let mut state = State {
            elements: Vec::new(),
            next_index: None,
            ordered_keys: Vec::new(),
            managed_cursors: Vec::new(),
        };
        for (key, value) in elements {
            state.insert(key, value);
        }
        state.ordered_keys = state
            .elements
            .iter()
            .map(|(key, _)| PhpString::from(key.bytes().into_owned()))
            .collect();
        Self {
            state: Arc::new(Mutex::new(state)),
        }
    }

    fn state(&self) -> MutexGuard<'_, State<V>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `offsetExists($key)`: `isset($this->elements[$key])`.
    pub fn offset_exists(&self, key: &Key) -> bool {
        self.state().get(key).is_some_and(|v| !v.is_null())
    }

    /// `offsetGet($key)`.
    ///
    /// # Errors
    ///
    /// PHP's `\OutOfBoundsException` when the key is not set.
    pub fn offset_get(&self, key: &Key) -> Result<V, Thrown> {
        match self.state().get(key) {
            Some(value) if !value.is_null() => Ok(value.clone()),
            _ => Err(Thrown::new(
                "OutOfBoundsException",
                format!(
                    "The offset \"{}\" does not exist.",
                    String::from_utf8_lossy(&key.bytes())
                ),
                0,
            )),
        }
    }

    /// `offsetSet($key, $value)`: `None` is `$map[] = $value`.
    pub fn offset_set(&self, key: Option<Key>, value: V) {
        let mut state = self.state();
        let key = if let Some(key) = key {
            if state.position(&key).is_none() {
                state
                    .ordered_keys
                    .push(PhpString::from(key.bytes().into_owned()));
            }
            key
        } else {
            let key = Key::Int(state.next_index.unwrap_or(0));
            state
                .ordered_keys
                .push(PhpString::from(key.bytes().into_owned()));
            key
        };
        state.insert(key, value);
    }

    /// `offsetUnset($key)`.
    pub fn offset_unset(&self, key: &Key) {
        let mut state = self.state();
        let needle = Value::String(PhpString::from(key.bytes().into_owned()));
        // array_search() compares loosely.
        let Some(position) = state
            .ordered_keys
            .iter()
            .position(|k| php_value::compare::loose_equals(&Value::String(k.clone()), &needle))
        else {
            return;
        };
        state.ordered_keys.remove(position);
        if let Some(index) = state.position(key) {
            state.elements.remove(index);
        }

        let position = i64::try_from(position).unwrap_or(i64::MAX);
        for cursor in &state.managed_cursors {
            if cursor.load(Ordering::SeqCst) >= position {
                cursor.fetch_sub(1, Ordering::SeqCst);
            }
        }
    }

    /// `getIterator()`.
    pub fn get_iterator(&self) -> OrderedHashMapIterator<V> {
        OrderedHashMapIterator::new(Arc::clone(&self.state))
    }

    /// `count()`.
    pub fn count(&self) -> usize {
        self.state().elements.len()
    }

    /// `iterator_to_array($map)`: the keys (as PHP array keys again) and
    /// the elements, in the map's order.
    pub fn to_vec(&self) -> Vec<(Key, V)> {
        let mut iterator = self.get_iterator();
        let mut out = Vec::new();
        iterator.rewind();
        while iterator.valid() {
            if let (Some(key), Some(value)) = (iterator.key(), iterator.current()) {
                out.push((Key::from_bytes(key.as_bytes()), value));
            }
            iterator.next();
        }
        out
    }
}

/// `OrderedHashMapIterator`.
#[derive(Debug)]
pub struct OrderedHashMapIterator<V> {
    state: Arc<Mutex<State<V>>>,
    cursor: Arc<AtomicI64>,
    cursor_id: usize,
    key: Option<PhpString>,
    current: Option<V>,
}

impl<V: MapValue> OrderedHashMapIterator<V> {
    fn new(state: Arc<Mutex<State<V>>>) -> Self {
        let cursor = Arc::new(AtomicI64::new(0));
        let cursor_id = {
            let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
            let id = guard.managed_cursors.len();
            guard.managed_cursors.push(Arc::clone(&cursor));
            id
        };
        Self {
            state,
            cursor,
            cursor_id,
            key: None,
            current: None,
        }
    }

    /// Reads the element at the cursor into `key` and `current`.
    fn load(&mut self, cursor: i64) {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = usize::try_from(cursor)
            .ok()
            .and_then(|i| state.ordered_keys.get(i))
            .cloned();
        if let Some(key) = entry {
            self.current = state.get(&Key::from_bytes(key.as_bytes())).cloned();
            self.key = Some(key);
        } else {
            self.key = None;
            self.current = None;
        }
    }

    /// `current()`: `None` is `null`.
    pub fn current(&self) -> Option<V> {
        self.current.clone()
    }

    /// `next()`.
    pub fn next(&mut self) {
        let cursor = self.cursor.fetch_add(1, Ordering::SeqCst) + 1;
        self.load(cursor);
    }

    /// `key()`: `None` is `null`.
    pub fn key(&self) -> Option<PhpString> {
        self.key.clone()
    }

    /// `valid()`.
    pub fn valid(&self) -> bool {
        self.key.is_some()
    }

    /// `rewind()`.
    pub fn rewind(&mut self) {
        self.cursor.store(0, Ordering::SeqCst);
        self.load(0);
    }
}

impl<V> Drop for OrderedHashMapIterator<V> {
    /// `__destruct()`: `array_splice($this->managedCursors, $this->cursorId,
    /// 1)`.
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if self.cursor_id < state.managed_cursors.len() {
            state.managed_cursors.remove(self.cursor_id);
        }
    }
}

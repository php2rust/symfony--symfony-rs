//! `RingBuffer`: an array of a fixed size, the oldest value overwritten
//! first.
//!
//! Upstream: symfony/intl Data/Util/RingBuffer.php

use crate::Error;

/// `RingBuffer`: `offsetExists()` is [`RingBuffer::contains`],
/// `offsetGet()` [`RingBuffer::get`], `offsetSet()` [`RingBuffer::set`],
/// `offsetUnset()` [`RingBuffer::unset`].
#[derive(Debug, Clone)]
pub struct RingBuffer<V> {
    values: Vec<Option<V>>,
    /// `$indices`: each key's slot, in PHP's array order.
    indices: Vec<(String, usize)>,
    cursor: usize,
    size: usize,
}

impl<V: Clone> RingBuffer<V> {
    /// `new RingBuffer($size)`.
    #[must_use]
    pub fn new(size: usize) -> Self {
        Self {
            values: Vec::new(),
            indices: Vec::new(),
            cursor: 0,
            size,
        }
    }

    fn slot(&self, key: &str) -> Option<usize> {
        self.indices.iter().find(|(k, _)| k == key).map(|(_, i)| *i)
    }

    /// `isset($buffer[$key])`.
    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.slot(key).is_some()
    }

    /// `$buffer[$key]`.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for a key that is not set.
    pub fn get(&self, key: &str) -> Result<V, Error> {
        self.slot(key)
            .and_then(|i| self.values.get(i).cloned().flatten())
            .ok_or_else(|| Error::OutOfBounds(format!("The index \"{key}\" does not exist.")))
    }

    /// `$buffer[$key] = $value`: overwrites the slot of the cursor, and
    /// forgets the key that had it.
    ///
    /// # Panics
    ///
    /// Never: PHP's `% 0` (a buffer of size 0) throws a
    /// `DivisionByZeroError`; here the cursor stays at 0.
    pub fn set(&mut self, key: &str, value: V) {
        if let Some(at) = self.indices.iter().position(|(_, i)| *i == self.cursor) {
            self.indices.remove(at);
        }
        if self.values.len() <= self.cursor {
            self.values.resize(self.cursor + 1, None);
        }
        self.values[self.cursor] = Some(value);
        match self.indices.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = self.cursor,
            None => self.indices.push((key.to_owned(), self.cursor)),
        }
        self.cursor = (self.cursor + 1).checked_rem(self.size).unwrap_or(0);
    }

    /// `unset($buffer[$key])`.
    pub fn unset(&mut self, key: &str) {
        if let Some(at) = self.indices.iter().position(|(k, _)| k == key) {
            let (_, slot) = self.indices.remove(at);
            if let Some(value) = self.values.get_mut(slot) {
                *value = None;
            }
        }
    }
}

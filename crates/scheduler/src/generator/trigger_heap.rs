//! Port of Symfony\Component\Scheduler\Generator\TriggerHeap.php: the next
//! runs, earliest first, then by message index.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Generator/TriggerHeap.php

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use php2rs_compatibility_tools::date::DateTimeImmutable;

use crate::recurring_message::RecurringMessage;

/// A heap entry: `[$time, $index, $recurringMessage]`.
#[derive(Debug, Clone)]
pub struct Entry {
    pub time: DateTimeImmutable,
    pub index: usize,
    pub message: RecurringMessage,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    /// `$value2[0] <=> $value1[0] ?: $value2[1] <=> $value1[1]`: the
    /// greatest entry (the heap's top) is the earliest.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .time
            .partial_cmp(&self.time)
            .unwrap_or(Ordering::Equal)
            .then_with(|| other.index.cmp(&self.index))
    }
}

/// `TriggerHeap` (an `\SplHeap`).
#[derive(Debug, Clone)]
pub struct TriggerHeap {
    /// `$time`: the time the heap was built for.
    pub time: DateTimeImmutable,
    heap: BinaryHeap<Entry>,
}

impl TriggerHeap {
    /// `new TriggerHeap($time)`.
    pub fn new(time: DateTimeImmutable) -> Self {
        Self {
            time,
            heap: BinaryHeap::new(),
        }
    }

    /// `insert([$time, $index, $message])`.
    pub fn insert(&mut self, time: DateTimeImmutable, index: usize, message: RecurringMessage) {
        self.heap.push(Entry {
            time,
            index,
            message,
        });
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// `top()`.
    pub fn top(&self) -> Option<&Entry> {
        self.heap.peek()
    }

    /// `extract()`.
    pub fn extract(&mut self) -> Option<Entry> {
        self.heap.pop()
    }
}

//! Port of `Symfony\Bridge\PhpUnit\DeprecationErrorHandler\DeprecationNotice`:
//! how often one deprecation message was triggered, in total and by the
//! `Class::method` that triggered it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/phpunit-bridge DeprecationErrorHandler/DeprecationNotice.php

use std::collections::HashMap;

/// The occurrences of one deprecation message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeprecationNotice {
    count: usize,
    /// `"$class::$method"` and its count, in the order PHP's array keeps
    /// them (first occurrence first).
    counts_by_caller: Vec<(String, usize)>,
    /// Where each caller is in `counts_by_caller`.
    index: HashMap<String, usize>,
}

impl DeprecationNotice {
    /// `new DeprecationNotice()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `addObjectOccurrence($class, $method)`: one more occurrence from
    /// `$class::$method`.
    pub fn add_object_occurrence(&mut self, class: &str, method: &str) {
        let caller = format!("{class}::{method}");
        if let Some(&at) = self.index.get(&caller) {
            self.counts_by_caller[at].1 += 1;
        } else {
            self.index
                .insert(caller.clone(), self.counts_by_caller.len());
            self.counts_by_caller.push((caller, 1));
        }
        self.count += 1;
    }

    /// `addProceduralOccurrence()`: one more occurrence from code outside
    /// any class.
    pub const fn add_procedural_occurrence(&mut self) {
        self.count += 1;
    }

    /// `getCountsByCaller()`: `"Class::method"` and its count, first
    /// caller first.
    pub fn get_counts_by_caller(&self) -> &[(String, usize)] {
        &self.counts_by_caller
    }

    /// `count()`: every occurrence, from objects and procedural code.
    pub const fn count(&self) -> usize {
        self.count
    }
}

//! Port of Symfony\Bundle\FrameworkBundle\DataCollector\AbstractDataCollector.php:
//! a `DataCollector` named after its class, with no template.
//!
//! A collector embeds an [`AbstractDataCollector`] (made with its class
//! name) and answers `getName()` and `getTemplate()` through it unless it
//! overrides them.
//!
//! Upstream: symfony/framework-bundle DataCollector/AbstractDataCollector.php

use std::ops::{Deref, DerefMut};

use symfony_http_kernel::data_collector::DataCollector;

/// `AbstractDataCollector`'s state: the `DataCollector` and the class of
/// the collector (`static::class`).
#[derive(Debug, Clone)]
pub struct AbstractDataCollector {
    base: DataCollector,
    class: String,
}

impl AbstractDataCollector {
    /// The base of a collector of class `class`.
    pub fn new(class: &str) -> Self {
        Self {
            base: DataCollector::new(),
            class: class.to_owned(),
        }
    }

    /// `getName()`: the collector's class.
    pub fn get_name(&self) -> String {
        self.class.clone()
    }

    /// `getTemplate()`: none.
    pub const fn get_template() -> Option<String> {
        None
    }
}

impl Deref for AbstractDataCollector {
    type Target = DataCollector;

    fn deref(&self) -> &DataCollector {
        &self.base
    }
}

impl DerefMut for AbstractDataCollector {
    fn deref_mut(&mut self) -> &mut DataCollector {
        &mut self.base
    }
}

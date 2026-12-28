//! `ConsumerInterface`, and [`Consumer`], a consumer as a PHP object (the
//! value a consumer locator gives).
//!
//! Upstream: symfony/remote-event Consumer/ConsumerInterface.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use crate::exception::Result;
use crate::remote_event::Event;

/// `Symfony\Component\RemoteEvent\Consumer\ConsumerInterface`.
pub const CONSUMER_INTERFACE: &str = "Symfony\\Component\\RemoteEvent\\Consumer\\ConsumerInterface";

/// `ConsumerInterface`.
pub trait ConsumerInterface: Send + Sync {
    /// `consume($event)`.
    ///
    /// # Errors
    ///
    /// What the consumer throws.
    fn consume(&self, event: &Event) -> Result<()>;
}

/// A consumer object of a class: the value a consumer locator gives.
#[derive(Clone)]
pub struct Consumer {
    class: String,
    consumer: Arc<dyn ConsumerInterface>,
}

impl Consumer {
    /// The object of class `class` that `consumer` implements.
    pub fn new(class: impl Into<String>, consumer: Arc<dyn ConsumerInterface>) -> Self {
        Self {
            class: class.into(),
            consumer,
        }
    }

    /// The consumer.
    pub fn consumer(&self) -> &Arc<dyn ConsumerInterface> {
        &self.consumer
    }
}

impl fmt::Debug for Consumer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Consumer")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for Consumer {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(CONSUMER_INTERFACE)
    }
}

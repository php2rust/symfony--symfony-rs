//! Port of Symfony\Component\Messenger\Stamp\BatchStamp.php: defers
//! sending a message until all the messages of its batch went through the
//! bus.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/BatchStamp.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::{StampInterface, stamp_instance_of};
use crate::Envelope;
use crate::exception::{Result, Throwable};
use crate::transport::batch_collector::BatchCollector;
use crate::transport::sender::Senders;

/// `BatchStamp` (final, internal).
#[derive(Clone)]
pub struct BatchStamp {
    collector: Arc<BatchCollector>,
    id: usize,
}

impl fmt::Debug for BatchStamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchStamp")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl BatchStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\BatchStamp";

    /// `new BatchStamp($collector, $id)`.
    pub(crate) const fn new(collector: Arc<BatchCollector>, id: usize) -> Self {
        Self { collector, id }
    }

    /// `defer($envelope, $senders, $eventDispatcher)`: whether sending is
    /// deferred, which it is not once the batch is over.
    pub fn defer(
        &self,
        envelope: &Envelope,
        senders: &Senders,
        event_dispatcher: Option<&Arc<dyn EventDispatcherInterface>>,
    ) -> bool {
        self.collector
            .defer(self.id, envelope, senders, event_dispatcher)
    }

    /// `onFailure($callback)`: registers what to do when the message is
    /// deferred but not sent in the end. The callback gets the exception of
    /// the sending, or `None` when the batch was dropped before. What it
    /// throws is ignored.
    pub fn on_failure(
        &self,
        callback: impl FnOnce(Option<&Throwable>) -> Result<()> + Send + 'static,
    ) {
        self.collector.on_failure(self.id, Box::new(callback));
    }
}

impl PhpObject for BatchStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, true)
    }
}

impl StampInterface for BatchStamp {}

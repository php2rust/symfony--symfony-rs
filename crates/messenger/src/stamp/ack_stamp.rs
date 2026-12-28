//! Port of Symfony\Component\Messenger\Stamp\AckStamp.php: how a batch
//! handler acks a message the worker received.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/AckStamp.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use super::{StampInterface, stamp_instance_of};
use crate::Envelope;
use crate::exception::{Result, Throwable};
use crate::handler::HandlerDescriptor;

/// `\Closure(Envelope, ?\Throwable)`.
pub type AckStampFn = Arc<dyn Fn(Envelope, Option<Throwable>) -> Result<()> + Send + Sync>;

/// `\Closure(HandlerDescriptor)`: asks to flush the batch handler in a
/// dispatch of its own.
pub type DeferFlushFn = Arc<dyn Fn(&HandlerDescriptor) + Send + Sync>;

/// `AckStamp`.
#[derive(Clone)]
pub struct AckStamp {
    ack: AckStampFn,
    defer_flush: Option<DeferFlushFn>,
}

impl fmt::Debug for AckStamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AckStamp").finish_non_exhaustive()
    }
}

impl AckStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\AckStamp";

    /// `new AckStamp($ack)`.
    pub fn new(
        ack: impl Fn(Envelope, Option<Throwable>) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            ack: Arc::new(ack),
            defer_flush: None,
        }
    }

    /// The same with `$deferFlush`.
    #[must_use]
    pub fn with_defer_flush(
        mut self,
        defer_flush: impl Fn(&HandlerDescriptor) + Send + Sync + 'static,
    ) -> Self {
        self.defer_flush = Some(Arc::new(defer_flush));
        self
    }

    /// `deferFlush($handlerDescriptor)`: asks to flush the batch handler
    /// in a dispatch of its own, right after the dispatch of the message;
    /// `false` when it should flush the batch now.
    pub fn defer_flush(&self, handler_descriptor: &HandlerDescriptor) -> bool {
        let Some(defer_flush) = &self.defer_flush else {
            return false;
        };
        defer_flush(handler_descriptor);
        true
    }

    /// `ack($envelope, $e)`.
    ///
    /// # Errors
    ///
    /// What the closure throws.
    pub fn ack(&self, envelope: Envelope, e: Option<Throwable>) -> Result<()> {
        (self.ack)(envelope, e)
    }
}

impl PhpObject for AckStamp {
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

impl StampInterface for AckStamp {}

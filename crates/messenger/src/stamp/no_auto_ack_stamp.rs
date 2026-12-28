//! Port of Symfony\Component\Messenger\Stamp\NoAutoAckStamp.php: a batch
//! handler that has not acked the message yet.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/NoAutoAckStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use super::{StampInterface, stamp_instance_of};
use crate::handler::HandlerDescriptor;

/// `NoAutoAckStamp`.
#[derive(Debug, Clone)]
pub struct NoAutoAckStamp {
    handler_descriptor: HandlerDescriptor,
}

impl NoAutoAckStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\NoAutoAckStamp";

    /// `new NoAutoAckStamp($handlerDescriptor)`.
    pub const fn new(handler_descriptor: HandlerDescriptor) -> Self {
        Self { handler_descriptor }
    }

    /// `getHandlerDescriptor()`.
    pub const fn get_handler_descriptor(&self) -> &HandlerDescriptor {
        &self.handler_descriptor
    }
}

impl PhpObject for NoAutoAckStamp {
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

impl StampInterface for NoAutoAckStamp {}

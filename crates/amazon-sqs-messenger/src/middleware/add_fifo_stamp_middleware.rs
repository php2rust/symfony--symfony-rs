//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Middleware\AddFifoStampMiddleware.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Middleware/AddFifoStampMiddleware.php

use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::stamp;

use crate::message_deduplication_aware_interface::message_deduplication_id;
use crate::message_group_aware_interface::message_group_id;
use crate::transport::AmazonSqsFifoStamp;

/// Adds an [`AmazonSqsFifoStamp`] with the group and deduplication ids a
/// message names.
#[derive(Debug, Default, Clone, Copy)]
pub struct AddFifoStampMiddleware;

impl AddFifoStampMiddleware {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Middleware\\AddFifoStampMiddleware";

    /// `new AddFifoStampMiddleware()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl MiddlewareInterface for AddFifoStampMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let message = envelope.get_message();
        let message_group_id = message_group_id(message);
        let message_deduplication_id = message_deduplication_id(message);

        if message_group_id.is_some() || message_deduplication_id.is_some() {
            envelope = envelope.with(vec![stamp(AmazonSqsFifoStamp::new(
                message_group_id,
                message_deduplication_id,
            ))]);
        }

        stack.next().handle(envelope, stack)
    }
}

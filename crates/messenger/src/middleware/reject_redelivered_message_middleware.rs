//! Port of `RejectRedeliveredMessageMiddleware`: rejects a message that
//! the AMQP transport received again (`AmqpReceivedStamp` of a
//! redelivered AMQP envelope), so that the retry logic runs.
//!
//! The stamp is symfony-amqp-messenger's, which this crate cannot name:
//! the envelope's last stamp of that class answers
//! `StampInterface::is_amqp_redelivery()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/RejectRedeliveredMessageMiddleware.php

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result};

/// symfony/amqp-messenger's `AmqpReceivedStamp`.
const AMQP_RECEIVED_STAMP: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpReceivedStamp";

/// `RejectRedeliveredMessageMiddleware`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RejectRedeliveredMessageMiddleware;

impl RejectRedeliveredMessageMiddleware {
    /// `RejectRedeliveredMessageMiddleware::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Middleware\\RejectRedeliveredMessageMiddleware";

    /// `new RejectRedeliveredMessageMiddleware()`.
    pub const fn new() -> Self {
        Self
    }
}

impl MiddlewareInterface for RejectRedeliveredMessageMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope
            .last(AMQP_RECEIVED_STAMP)
            .is_some_and(|stamp| stamp.is_amqp_redelivery())
        {
            return Err(MessengerException::new(
                ExceptionClass::RejectRedeliveredMessage,
                "Redelivered message from AMQP detected that will be rejected and trigger the retry logic.",
            )
            .into_throwable());
        }

        stack.next().handle(envelope, stack)
    }
}

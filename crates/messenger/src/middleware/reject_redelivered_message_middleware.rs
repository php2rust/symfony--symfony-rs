//! Port of `RejectRedeliveredMessageMiddleware`: rejects a message that
//! the AMQP transport received again (`AmqpReceivedStamp` of a
//! redelivered AMQP envelope), so that the retry logic runs.
//!
//! The AMQP bridge is not ported: no envelope has an `AmqpReceivedStamp`
//! here, so the middleware calls the next one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/RejectRedeliveredMessageMiddleware.php

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::Result;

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
        stack.next().handle(envelope, stack)
    }
}

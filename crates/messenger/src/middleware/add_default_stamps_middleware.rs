//! Port of `AddDefaultStampsMiddleware`: adds the default stamps of a
//! `DefaultStampsProviderInterface` message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/AddDefaultStampsMiddleware.php

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::Result;
use crate::message::default_stamps_of;

/// `AddDefaultStampsMiddleware`.
#[derive(Debug, Default)]
pub struct AddDefaultStampsMiddleware;

impl AddDefaultStampsMiddleware {
    /// `new AddDefaultStampsMiddleware()`.
    pub const fn new() -> Self {
        Self
    }
}

impl MiddlewareInterface for AddDefaultStampsMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\AddDefaultStampsMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if let Some(stamps) = default_stamps_of(envelope.get_message()) {
            for stamp in stamps {
                if envelope.last(stamp.class()).is_none() {
                    envelope = envelope.with([stamp]);
                }
            }
        }

        stack.next().handle(envelope, stack)
    }
}

//! Middleware that only look at the envelope's stamps:
//! `ActivationMiddleware`, `AddBusNameStampMiddleware` and
//! `FailedMessageProcessingMiddleware`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/ActivationMiddleware.php Middleware/AddBusNameStampMiddleware.php Middleware/FailedMessageProcessingMiddleware.php

use std::fmt;

use super::{Middleware, MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::Result;
use crate::stamp::{BusNameStamp, ReceivedStamp, SentToFailureTransportStamp};

/// The `bool|callable $activated` argument.
pub enum Activated {
    Bool(bool),
    Callable(Box<dyn Fn(&Envelope) -> bool + Send + Sync>),
}

/// `ActivationMiddleware`: runs the inner middleware only when activated.
pub struct ActivationMiddleware {
    inner: Middleware,
    activated: Activated,
}

impl fmt::Debug for ActivationMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActivationMiddleware")
            .finish_non_exhaustive()
    }
}

impl ActivationMiddleware {
    /// `new ActivationMiddleware($inner, $activated)`.
    pub fn new(inner: Middleware, activated: Activated) -> Self {
        Self { inner, activated }
    }
}

impl MiddlewareInterface for ActivationMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\ActivationMiddleware".to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let activated = match &self.activated {
            Activated::Bool(activated) => *activated,
            Activated::Callable(activated) => activated(&envelope),
        };
        if activated {
            return self.inner.handle(envelope, stack);
        }
        stack.next().handle(envelope, stack)
    }
}

/// `AddBusNameStampMiddleware`.
#[derive(Debug, Clone)]
pub struct AddBusNameStampMiddleware {
    bus_name: String,
}

impl AddBusNameStampMiddleware {
    /// `new AddBusNameStampMiddleware($busName)`.
    pub fn new(bus_name: impl Into<String>) -> Self {
        Self {
            bus_name: bus_name.into(),
        }
    }
}

impl MiddlewareInterface for AddBusNameStampMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\AddBusNameStampMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope.last(BusNameStamp::CLASS).is_none() {
            envelope = envelope.with_stamp(BusNameStamp::new(self.bus_name.clone()));
        }
        stack.next().handle(envelope, stack)
    }
}

/// `FailedMessageProcessingMiddleware`.
#[derive(Debug, Clone, Default)]
pub struct FailedMessageProcessingMiddleware {
    failure_transport_names: Option<Vec<String>>,
}

impl FailedMessageProcessingMiddleware {
    /// `new FailedMessageProcessingMiddleware($failureTransportNames)`: the
    /// names of the failure transports, or `None` to trust the
    /// `SentToFailureTransportStamp` of messages received from any
    /// transport.
    pub const fn new(failure_transport_names: Option<Vec<String>>) -> Self {
        Self {
            failure_transport_names,
        }
    }
}

impl MiddlewareInterface for FailedMessageProcessingMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\FailedMessageProcessingMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        // look for messages received from a failure transport and decorated with the SentToFailureTransportStamp
        if let Some(received_stamp) = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
            && self
                .failure_transport_names
                .as_ref()
                .is_none_or(|names| names.contains(received_stamp.get_transport_name()))
            && let Some(sent_to_failure_stamp) =
                envelope.last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        {
            // mark the message as "received" from the original transport
            // this guarantees the same behavior as when originally received
            envelope = envelope.with_stamp(ReceivedStamp::new(
                sent_to_failure_stamp.get_original_receiver_name().clone(),
            ));
        }
        stack.next().handle(envelope, stack)
    }
}

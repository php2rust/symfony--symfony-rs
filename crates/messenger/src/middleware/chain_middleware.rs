//! Port of Symfony\Component\Messenger\Middleware\ChainMiddleware.php:
//! dispatches the next message of a `ChainStamp` once the current message
//! is handled.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/ChainMiddleware.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;

use super::{MiddlewareInterface, StackInterface};
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::stamp::{
    BusNameStamp, ChainStamp, DispatchAfterCurrentBusStamp, DispatchOnFailureStamp,
    NON_SENDABLE_STAMP_INTERFACE, NoAutoAckStamp, ReceivedStamp, SentStamp, TransportNamesStamp,
    TrustStamp, stamp_as,
};
use crate::transport::sender::SendersLocatorInterface;
use crate::{Envelope, MessageBusInterface};

const RUNTIME_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\RuntimeException";

/// `ChainMiddleware` (final).
///
/// The next message is dispatched with a `DispatchAfterCurrentBusStamp`;
/// the remaining messages travel with it in a new `ChainStamp`. When the
/// current message was received from a transport, a next message without a
/// transport of its own is sent to that transport.
pub struct ChainMiddleware {
    bus: Arc<dyn MessageBusInterface>,
    senders_locator: Arc<dyn SendersLocatorInterface>,
}

impl fmt::Debug for ChainMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChainMiddleware").finish_non_exhaustive()
    }
}

impl ChainMiddleware {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Middleware\\ChainMiddleware";

    /// `new ChainMiddleware($bus, $sendersLocator)`.
    pub fn new(
        bus: Arc<dyn MessageBusInterface>,
        senders_locator: Arc<dyn SendersLocatorInterface>,
    ) -> Self {
        Self {
            bus,
            senders_locator,
        }
    }

    /// `sendToTransport()`: sends the next message to the given transport
    /// when it has no transport of its own.
    fn send_to_transport(&self, next: Envelope, transport_name: &str) -> Result<Envelope> {
        if !next.all_of(TransportNamesStamp::CLASS).is_empty() || self.has_senders(&next)? {
            return Ok(next);
        }

        let routed = next.with_stamp(TransportNamesStamp::new([transport_name]));

        match self.has_senders(&routed) {
            Ok(true) => Ok(routed),
            Ok(false) => Ok(next),
            // the transport is not a sender
            Err(e) if e.is_a(RUNTIME_EXCEPTION) => Ok(next),
            Err(e) => Err(e),
        }
    }

    fn has_senders(&self, envelope: &Envelope) -> Result<bool> {
        Ok(!self.senders_locator.get_senders(envelope)?.is_empty())
    }
}

impl MiddlewareInterface for ChainMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let sent_stamps = envelope.all_of(SentStamp::CLASS).len();
        let envelope = stack.next().handle(envelope, stack)?;

        let mut messages: Vec<Object> = envelope
            .all_of(ChainStamp::CLASS)
            .iter()
            .filter_map(stamp_as::<ChainStamp>)
            .flat_map(|stamp| stamp.get_messages().iter().cloned())
            .collect();

        // sent by this dispatch, including a received message that a worker sends again, as an outbox relay does
        if messages.is_empty() || envelope.all_of(SentStamp::CLASS).len() > sent_stamps {
            return Ok(envelope);
        }

        if let Some(no_auto_ack_stamp) = envelope.last_of::<NoAutoAckStamp>(NoAutoAckStamp::CLASS) {
            return Err(MessengerException::new(
                ExceptionClass::Logic,
                format!(
                    "A message handled by the batch handler \"{}\" cannot carry a \"{}\".",
                    no_auto_ack_stamp.get_handler_descriptor().get_name(),
                    ChainStamp::CLASS
                ),
            )
            .into());
        }

        let mut next = Envelope::wrap(messages.remove(0), Vec::new())
            .without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE)
            .with_stamp(DispatchAfterCurrentBusStamp::default());

        if !messages.is_empty() {
            next = next.with_stamp(ChainStamp::new(messages)?);
        }

        for class in [BusNameStamp::CLASS, DispatchOnFailureStamp::CLASS] {
            if next.last(class).is_none()
                && let Some(stamp) = envelope.last(class)
            {
                next = next.with([stamp]);
            }
        }

        if !TrustStamp::is_envelope_trusted(&envelope) {
            next = next.with_stamp(TrustStamp::untrusted());
        }

        if let Some(received_stamp) = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS) {
            next = self.send_to_transport(next, received_stamp.get_transport_name())?;
        }

        self.bus.dispatch(next.into_object(), Vec::new())?;

        Ok(envelope)
    }
}

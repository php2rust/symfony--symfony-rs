//! Port of Symfony\Component\Messenger\Middleware\DecodeFailedMessageMiddleware.php:
//! replays the transport serializer when a message could not be decoded
//! initially.
//!
//! The serializer locator holds serializers only, so upstream's check
//! that a service implements `SerializerInterface` cannot fail here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/DecodeFailedMessageMiddleware.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::container::ContainerInterface;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable};
use crate::message::default_stamps_of;
use crate::stamp::{
    BusNameStamp, NON_SENDABLE_STAMP_INTERFACE, ReceivedStamp, SentToFailureTransportStamp, Stamp,
    TransportMessageIdStamp, TrustStamp, UnverifiedDecodingFailureStamp,
};
use crate::transport::serialization::SerializerInterface;

const UNRECOVERABLE_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Exception\\UnrecoverableExceptionInterface";

/// `DecodeFailedMessageMiddleware` (final).
pub struct DecodeFailedMessageMiddleware {
    serializer_locator: Arc<dyn ContainerInterface<dyn SerializerInterface>>,
    failure_transport_names: Option<Vec<String>>,
}

impl std::fmt::Debug for DecodeFailedMessageMiddleware {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecodeFailedMessageMiddleware")
            .finish_non_exhaustive()
    }
}

impl DecodeFailedMessageMiddleware {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Middleware\\DecodeFailedMessageMiddleware";

    /// `new DecodeFailedMessageMiddleware($serializerLocator)`.
    pub fn new(serializer_locator: Arc<dyn ContainerInterface<dyn SerializerInterface>>) -> Self {
        Self {
            serializer_locator,
            failure_transport_names: None,
        }
    }

    /// The same with `$failureTransportNames`: the names of the failure
    /// transports. Without them, the `SentToFailureTransportStamp` of
    /// messages received from any transport is trusted.
    #[must_use]
    pub fn with_failure_transport_names(
        mut self,
        failure_transport_names: Option<Vec<String>>,
    ) -> Self {
        self.failure_transport_names = failure_transport_names;
        self
    }

    /// The name of the transport whose serializer reads the failure.
    fn transport_name(&self, envelope: &Envelope) -> Option<String> {
        let received = envelope
            .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
            .map(|stamp| stamp.get_transport_name().clone());
        // a failure received from a failure transport, or redispatched from it, is decoded by the serializer of its original transport
        let from_failure_transport = match (&received, &self.failure_transport_names) {
            (Some(name), Some(names)) => names.contains(name),
            _ => true,
        };
        from_failure_transport
            .then(|| {
                envelope.last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
            })
            .flatten()
            .map(|stamp| stamp.get_original_receiver_name().clone())
            .or(received)
    }
}

/// `$e->getPrevious()` when it is an `UnrecoverableExceptionInterface`.
fn unrecoverable_cause(failure: &MessengerException) -> Option<Throwable> {
    failure
        .previous
        .clone()
        .filter(|previous| previous.is_a(UNRECOVERABLE_EXCEPTION_INTERFACE))
}

/// The message of the envelope, if it is a `MessageDecodingFailedException`.
pub(crate) fn decoding_failure(envelope: &Envelope) -> Option<&MessengerException> {
    envelope
        .get_message()
        .downcast_ref::<MessengerException>()
        .filter(|exception| matches!(exception.class, ExceptionClass::MessageDecodingFailed(_)))
}

/// `array_merge(...array_values($envelope->all()))`.
fn all_stamps(envelope: &Envelope) -> Vec<Stamp> {
    envelope
        .all()
        .iter()
        .flat_map(|(_, stamps)| stamps.iter().cloned())
        .collect()
}

/// The failed envelope with the stamps that the decoded message can get.
fn kept_stamps(envelope: &Envelope, decoded_envelope: &Envelope) -> Result<Envelope> {
    let unverified =
        envelope.last_of::<UnverifiedDecodingFailureStamp>(UnverifiedDecodingFailureStamp::CLASS);
    let trusted = TrustStamp::last_is_trusted(envelope);
    let envelope = envelope
        .without_all(UnverifiedDecodingFailureStamp::CLASS)
        .without_all(TrustStamp::CLASS);
    let message = decoded_envelope.get_message();

    if trusted
        || !(TrustStamp::last_is_trusted(decoded_envelope)
            || unverified
                .as_ref()
                .is_some_and(|stamp| stamp.requires_signature(message)))
    {
        return Ok(envelope);
    }

    // the bus of the failure was chosen from stamps that nothing verified
    let bus_name = |envelope: &Envelope| {
        envelope
            .last_of::<BusNameStamp>(BusNameStamp::CLASS)
            .map(|stamp| stamp.get_bus_name().clone())
    };
    if let (Some(bus), Some(failure_bus)) = (bus_name(decoded_envelope), bus_name(&envelope))
        && bus != failure_bus
    {
        return Err(MessengerException::new(
            ExceptionClass::InvalidMessageSignature,
            format!(
                "The unverified decoding failure of message \"{}\" is on the \"{failure_bus}\" bus, but the message belongs to the \"{bus}\" bus.",
                Value::Object(Arc::clone(message)).debug_type()
            ),
        )
        .into());
    }

    // the stamps an unverified failure was decoded with must not reach a signed message: keep only the ones added since,
    // and the original transport, which already chose the serializer above and routes the message to its handlers.
    // Without the marker of a signing serializer, the stamps added since are the ones no transport can carry, and the id the receiver gave the failure.
    let transport_message_id = envelope.last(TransportMessageIdStamp::CLASS);
    let keep = |stamp: &Stamp| {
        stamp.class() == SentToFailureTransportStamp::CLASS
            || unverified.as_ref().map_or_else(
                || {
                    stamp.instance_of(NON_SENDABLE_STAMP_INTERFACE)
                        || transport_message_id
                            .as_ref()
                            .is_some_and(|id| Arc::ptr_eq(id, stamp))
                },
                |unverified| {
                    !unverified
                        .stamps
                        .iter()
                        .any(|other| Arc::ptr_eq(other, stamp))
                },
            )
    };
    let stamps = all_stamps(&envelope).into_iter().filter(keep).collect();
    Ok(Envelope::new(Arc::clone(envelope.get_message()), stamps))
}

impl MiddlewareInterface for DecodeFailedMessageMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let Some(message) = decoding_failure(&envelope) else {
            return stack.next().handle(envelope, stack);
        };

        let transport_name = self.transport_name(&envelope).ok_or_else(|| {
            Arc::new(MessengerException::new(
                ExceptionClass::Logic,
                "A ReceivedStamp is required to decode a serialized envelope message.",
            )) as Throwable
        })?;

        let serializer = self
            .serializer_locator
            .has(&transport_name)
            .then(|| self.serializer_locator.get(&transport_name))
            .flatten()
            .ok_or_else(|| {
                Arc::new(MessengerException::new(
                    ExceptionClass::Logic,
                    format!("No serializer is configured for the \"{transport_name}\" transport."),
                )) as Throwable
            })?;

        let encoded = message.encoded_envelope().cloned().unwrap_or_default();
        let decoded_envelope = match serializer.decode(&encoded) {
            Ok(decoded) => decoded,
            Err(e) => {
                let Some(failure) = crate::exception::downcast::<MessengerException>(&e)
                    .filter(|f| matches!(f.class, ExceptionClass::MessageDecodingFailed(_)))
                else {
                    return Err(e);
                };
                // the stamps of a thrown failure are lost and its retries
                // cannot be counted, so it should not be retried
                return Err(unrecoverable_cause(failure).unwrap_or_else(|| {
                    Arc::new(
                        MessengerException::new(
                            ExceptionClass::UnrecoverableMessageHandling,
                            failure.message.clone(),
                        )
                        .with_code(failure.code)
                        .with_previous(Arc::clone(&e)),
                    ) as Throwable
                }));
            }
        };

        if let Some(failure) = decoding_failure(&decoded_envelope) {
            // retry listeners look at the thrown exception only: surface an
            // unrecoverable cause so that the message skips retries
            return Err(unrecoverable_cause(failure)
                .unwrap_or_else(|| Arc::new(failure.clone()) as Throwable));
        }

        let received = envelope.last(ReceivedStamp::CLASS).is_some();
        let trust = envelope.last_of::<TrustStamp>(TrustStamp::CLASS);
        let decoded_trust = decoded_envelope.last_of::<TrustStamp>(TrustStamp::CLASS);
        let failed_envelope = kept_stamps(&envelope, &decoded_envelope)?;
        let decoded_envelope = decoded_envelope.without_all(TrustStamp::CLASS);

        // the failed envelope holds the stamps its own decoding kept and the ones added since: they replace the decoded stamps of the same class
        let mut stamps = all_stamps(&failed_envelope);
        for (class, class_stamps) in decoded_envelope.all() {
            if failed_envelope.all().iter().all(|(c, _)| c != class) {
                stamps.extend(class_stamps.iter().cloned());
            }
        }
        let mut envelope = Envelope::new(Arc::clone(decoded_envelope.get_message()), stamps);

        if trust.is_some() || decoded_trust.is_some() {
            // the message gets the stamps of the failure: it is trusted only when both were
            let trusted = [&trust, &decoded_trust]
                .iter()
                .all(|stamp| stamp.as_ref().is_some_and(TrustStamp::is_trusted));
            envelope = envelope.with_stamp(if trusted {
                TrustStamp::trusted()
            } else {
                TrustStamp::untrusted()
            });
        }

        if !received {
            // a failure redispatched from the failure transport keeps this stamp only to find its serializer
            envelope = envelope.without_all(SentToFailureTransportStamp::CLASS);
        }

        // the default stamps middleware saw the failure, not the decoded
        // message
        if let Some(defaults) = default_stamps_of(envelope.get_message()) {
            for stamp in defaults {
                if envelope.last(stamp.class()).is_none() {
                    envelope = envelope.with([stamp]);
                }
            }
        }

        stack.next().handle(envelope, stack)
    }
}

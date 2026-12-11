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

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::container::ContainerInterface;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable};
use crate::message::default_stamps_of;
use crate::stamp::{ReceivedStamp, SentToFailureTransportStamp, Stamp};
use crate::transport::serialization::SerializerInterface;

const UNRECOVERABLE_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Exception\\UnrecoverableExceptionInterface";

/// `DecodeFailedMessageMiddleware` (final).
pub struct DecodeFailedMessageMiddleware {
    serializer_locator: Arc<dyn ContainerInterface<dyn SerializerInterface>>,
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
        Self { serializer_locator }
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
fn decoding_failure(envelope: &Envelope) -> Option<&MessengerException> {
    envelope
        .get_message()
        .downcast_ref::<MessengerException>()
        .filter(|exception| matches!(exception.class, ExceptionClass::MessageDecodingFailed(_)))
}

impl MiddlewareInterface for DecodeFailedMessageMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let Some(message) = decoding_failure(&envelope) else {
            return stack.next().handle(envelope, stack);
        };

        // When retrying from the failure transport, use the original
        // transport name so we can look up the correct serializer; fall
        // back to the current ReceivedStamp.
        let transport_name = envelope
            .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
            .map(|stamp| stamp.get_original_receiver_name().clone())
            .or_else(|| {
                envelope
                    .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
                    .map(|stamp| stamp.get_transport_name().clone())
            })
            .ok_or_else(|| {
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

        // the failed envelope holds the stamps its own decoding kept and
        // the ones added since: they replace the decoded stamps of the
        // same class
        let mut stamps: Vec<Stamp> = Vec::new();
        for (_, class_stamps) in envelope.all() {
            stamps.extend(class_stamps.iter().cloned());
        }
        for (class, class_stamps) in decoded_envelope.all() {
            if envelope.all().iter().all(|(c, _)| c != class) {
                stamps.extend(class_stamps.iter().cloned());
            }
        }
        let mut envelope = Envelope::new(decoded_envelope.get_message().clone(), stamps);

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

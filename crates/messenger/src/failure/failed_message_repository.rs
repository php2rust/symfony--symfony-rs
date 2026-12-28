//! Port of Symfony\Component\Messenger\Failure\FailedMessageRepository.php:
//! reads and removes the messages pending in the failure transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Failure/FailedMessageRepository.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use super::FailedMessageFilter;
use crate::container::ServiceProviderInterface;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::stamp::{
    NON_SENDABLE_STAMP_INTERFACE, SentToFailureTransportStamp, TransportMessageIdStamp, TrustStamp,
    UnverifiedDecodingFailureStamp, stamp,
};
use crate::transport::receiver::{
    ListableReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use crate::transport::serialization::PhpSerializer;
use crate::{Envelope, MessageBusInterface};

/// The failure transports by name.
pub type FailureTransports = Arc<dyn ServiceProviderInterface<dyn ReceiverInterface>>;

/// `FailedMessageRepository` (final).
#[derive(Clone)]
pub struct FailedMessageRepository {
    failure_transports: FailureTransports,
    global_failure_transport_name: Option<String>,
    php_serializer: Option<Arc<PhpSerializer>>,
    message_bus: Option<Arc<dyn MessageBusInterface>>,
}

impl fmt::Debug for FailedMessageRepository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FailedMessageRepository")
            .field(
                "global_failure_transport_name",
                &self.global_failure_transport_name,
            )
            .finish_non_exhaustive()
    }
}

/// `acceptPhpIncompleteClass()` until dropped.
pub(crate) struct AcceptIncomplete<'a>(Option<&'a PhpSerializer>);

impl<'a> AcceptIncomplete<'a> {
    pub(crate) fn new(serializer: Option<&'a Arc<PhpSerializer>>) -> Self {
        let serializer = serializer.map(|serializer| &**serializer);
        if let Some(serializer) = serializer {
            serializer.accept_php_incomplete_class();
        }
        Self(serializer)
    }
}

impl Drop for AcceptIncomplete<'_> {
    fn drop(&mut self) {
        if let Some(serializer) = self.0 {
            serializer.reject_php_incomplete_class();
        }
    }
}

fn invalid_argument(message: String) -> crate::exception::Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into()
}

impl FailedMessageRepository {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Failure\\FailedMessageRepository";

    /// `new FailedMessageRepository($failureTransports,
    /// $globalFailureTransportName, $phpSerializer, $messageBus)`.
    pub fn new(
        failure_transports: FailureTransports,
        global_failure_transport_name: Option<String>,
        php_serializer: Option<Arc<PhpSerializer>>,
        message_bus: Option<Arc<dyn MessageBusInterface>>,
    ) -> Self {
        Self {
            failure_transports,
            global_failure_transport_name,
            php_serializer,
            message_bus,
        }
    }

    /// `FailedMessageRepository::getMessageId($envelope)`.
    pub fn get_message_id(envelope: &Envelope) -> Value {
        crate::worker::message_id(envelope)
    }

    /// `FailedMessageRepository::prepareForRedispatch($envelope)`: strips
    /// the stamps that must not survive a redispatch.
    pub fn prepare_for_redispatch(envelope: &Envelope) -> Envelope {
        // DecodeFailedMessageMiddleware needs these non-sendable stamps to keep the stamps of an unverified decoding failure away from a signed message,
        // and a signing transport needs the second one: without its ReceivedStamp, the message would look dispatched in this process
        let trust = envelope
            .last(TrustStamp::CLASS)
            .unwrap_or_else(|| stamp(TrustStamp::untrusted()));
        let prepared = envelope
            .without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE)
            .without_all(TransportMessageIdStamp::CLASS)
            .with(
                envelope
                    .all_of(UnverifiedDecodingFailureStamp::CLASS)
                    .iter()
                    .cloned(),
            )
            .with([trust]);

        // DecodeFailedMessageMiddleware needs it to find the serializer of a decoding failure, and removes it once decoded
        if crate::middleware::decoding_failure(&prepared).is_some() {
            prepared
        } else {
            prepared.without_all(SentToFailureTransportStamp::CLASS)
        }
    }

    /// `getTransportNames()`.
    pub fn get_transport_names(&self) -> Vec<String> {
        self.failure_transports.get_provided_services()
    }

    /// `getGlobalTransportName()`.
    pub fn get_global_transport_name(&self) -> Option<&str> {
        self.global_failure_transport_name.as_deref()
    }

    /// `supportsListing($transport)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown failure transport.
    pub fn supports_listing(&self, transport: Option<&str>) -> Result<bool> {
        Ok(self
            .get_receiver(transport)?
            .as_listable_receiver()
            .is_some())
    }

    /// `count($transport)`: `None` when the transport cannot count its
    /// messages.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown failure transport; what
    /// the transport throws.
    pub fn count(&self, transport: Option<&str>) -> Result<Option<i64>> {
        self.get_receiver(transport)?
            .as_message_count_aware()
            .map(MessageCountAwareInterface::get_message_count)
            .transpose()
    }

    /// `find($id, $transport)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown failure transport or
    /// one that cannot list; what the transport throws.
    pub fn find(&self, id: &Value, transport: Option<&str>) -> Result<Option<Envelope>> {
        let receiver = self.get_receiver(transport)?;
        let receiver = self.listable(&*receiver, transport)?;
        let _accept = AcceptIncomplete::new(self.php_serializer.as_ref());
        receiver.find(id)
    }

    /// `all($transport, $filter, $limit)`: the limit bounds the number of
    /// messages that match the filter.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown failure transport or
    /// one that cannot list; what the transport throws.
    pub fn all(
        &self,
        transport: Option<&str>,
        filter: Option<&FailedMessageFilter>,
        limit: Option<i64>,
    ) -> Result<Vec<Envelope>> {
        let receiver = self.get_receiver(transport)?;
        let receiver = self.listable(&*receiver, transport)?;
        let _accept = AcceptIncomplete::new(self.php_serializer.as_ref());

        let Some(filter) = filter.filter(|filter| !filter.is_empty()) else {
            return receiver.all(limit);
        };
        if limit.is_some_and(|limit| limit < 1) {
            return Ok(Vec::new());
        }
        let limit = limit.map_or(usize::MAX, |limit| {
            usize::try_from(limit).unwrap_or(usize::MAX)
        });

        receiver
            .all_lazily(None)
            .filter(|envelope| {
                envelope
                    .as_ref()
                    .map_or(true, |envelope| filter.matches(envelope))
            })
            .take(limit)
            .collect()
    }

    /// `remove($envelope, $transport)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown failure transport; what
    /// the transport throws.
    pub fn remove(&self, envelope: &Envelope, transport: Option<&str>) -> Result<()> {
        self.get_receiver(transport)?.reject(envelope)
    }

    /// `redispatch($envelope, $transport)`: dispatches the message again
    /// and drops it from the failure transport.
    ///
    /// # Errors
    ///
    /// A `LogicException` without a message bus; what the bus or the
    /// transport throws.
    pub fn redispatch(&self, envelope: &Envelope, transport: Option<&str>) -> Result<()> {
        let Some(message_bus) = &self.message_bus else {
            return Err(MessengerException::new(
                ExceptionClass::Logic,
                "Cannot redispatch a failed message without a message bus.",
            )
            .into());
        };

        message_bus.dispatch(
            Self::prepare_for_redispatch(envelope).into_object(),
            Vec::new(),
        )?;

        // ack rather than reject: the failure transport is done with this message
        self.get_receiver(transport)?.ack(envelope)
    }

    /// `getReceiver($transport)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown failure transport, or
    /// without a name when there is no default one.
    pub fn get_receiver(&self, transport: Option<&str>) -> Result<Arc<dyn ReceiverInterface>> {
        let Some(transport) = transport.or(self.global_failure_transport_name.as_deref()) else {
            return Err(invalid_argument(format!(
                "No default failure transport is defined. Available transports are: \"{}\".",
                self.get_transport_names().join("\", \"")
            )));
        };

        self.failure_transports
            .has(transport)
            .then(|| self.failure_transports.get(transport))
            .flatten()
            .ok_or_else(|| {
                invalid_argument(format!(
                    "The \"{transport}\" failure transport was not found. Available transports are: \"{}\".",
                    self.get_transport_names().join("\", \"")
                ))
            })
    }

    fn listable<'r>(
        &self,
        receiver: &'r dyn ReceiverInterface,
        transport: Option<&str>,
    ) -> Result<&'r dyn ListableReceiverInterface> {
        receiver.as_listable_receiver().ok_or_else(|| {
            invalid_argument(format!(
                "The \"{}\" failure transport does not support listing messages.",
                transport
                    .or(self.global_failure_transport_name.as_deref())
                    .unwrap_or_default()
            ))
        })
    }
}

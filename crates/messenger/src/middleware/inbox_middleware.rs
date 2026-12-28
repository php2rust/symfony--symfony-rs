//! Port of Symfony\Component\Messenger\Middleware\InboxMiddleware.php:
//! records the received messages in the inbox of their transport, and skips
//! the handlers of the messages it recorded already.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/InboxMiddleware.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_log::{LoggerInterface, context};

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::container::ContainerInterface;
use crate::exception::{Result, thrown};
use crate::inbox::InboxInterface;
use crate::stamp::{
    FlushBatchHandlersStamp, MessageIdStamp, NoAutoAckStamp, ReceivedStamp,
    SentToFailureTransportStamp,
};

/// `InboxMiddleware` (final). The middleware that opens the database
/// transaction of the handlers must run before this one.
pub struct InboxMiddleware {
    inboxes: Arc<dyn ContainerInterface<dyn InboxInterface>>,
    failure_transport_names: Vec<String>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl fmt::Debug for InboxMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InboxMiddleware").finish_non_exhaustive()
    }
}

impl InboxMiddleware {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Middleware\\InboxMiddleware";

    /// `new InboxMiddleware($inboxes, $failureTransportNames, $logger)`:
    /// the inboxes by name of the transport they record the messages of.
    pub fn new(
        inboxes: Arc<dyn ContainerInterface<dyn InboxInterface>>,
        failure_transport_names: Vec<String>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            inboxes,
            failure_transport_names,
            logger,
        }
    }

    /// `getConsumer($envelope)`: the name of the transport whose inbox
    /// records the envelope, if any.
    pub fn get_consumer(&self, envelope: &Envelope) -> Option<String> {
        envelope.last(MessageIdStamp::CLASS)?;
        self.get_transport_name(envelope)
    }

    fn get_transport_name(&self, envelope: &Envelope) -> Option<String> {
        let mut transport_name = envelope
            .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)?
            .get_transport_name()
            .clone();

        // the inbox decided about each message of a batch when the batch handler buffered the message
        if envelope.last(FlushBatchHandlersStamp::CLASS).is_some() {
            return None;
        }

        // the stamp is trusted only when the configuration says that the message comes from a failure transport
        if self.failure_transport_names.contains(&transport_name)
            && let Some(stamp) =
                envelope.last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        {
            transport_name.clone_from(stamp.get_original_receiver_name());
        }

        self.inboxes.has(&transport_name).then_some(transport_name)
    }
}

impl MiddlewareInterface for InboxMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let Some(transport_name) = self.get_transport_name(&envelope) else {
            return stack.next().handle(envelope, stack);
        };

        let class = envelope.message_class().to_owned();
        let log_context = || {
            context([
                ("class", Value::from(class.as_str())),
                ("transport", Value::from(transport_name.as_str())),
            ])
        };

        let Some(message_id) = envelope.last_of::<MessageIdStamp>(MessageIdStamp::CLASS) else {
            if let Some(logger) = &self.logger {
                logger.warning(
                    "The inbox of the \"{transport}\" transport cannot record message {class} without an id",
                    log_context(),
                );
            }

            return stack.next().handle(envelope, stack);
        };

        let inbox = self.inboxes.get(&transport_name).ok_or_else(|| {
            thrown(
                "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                format!("The inbox of the \"{transport_name}\" transport was not found."),
            )
        })?;

        if !inbox.record(&transport_name, message_id.get_id())? {
            if let Some(logger) = &self.logger {
                logger.info(
                    "Skipping message {class}, recorded already by the inbox of the \"{transport}\" transport",
                    log_context(),
                );
            }

            return Ok(envelope);
        }

        let envelope = stack.next().handle(envelope, stack)?;

        if envelope.last(NoAutoAckStamp::CLASS).is_some() {
            inbox.forget(&transport_name, message_id.get_id())?;
        }

        Ok(envelope)
    }
}

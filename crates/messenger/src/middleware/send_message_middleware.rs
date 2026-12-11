//! Port of Symfony\Component\Messenger\Middleware\SendMessageMiddleware.php:
//! sends a message to its transports instead of handling it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/SendMessageMiddleware.php

use std::sync::Arc;

use php_value::Value;
use psr_log::{LoggerInterface, context};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::event::{MessageSentToTransportsEvent, SendMessageToTransportsEvent};
use crate::exception::{ExceptionClass, MessengerException, Result, from_dispatcher_error};
use crate::stamp::{FlushBatchHandlersStamp, ReceivedStamp, SentStamp};
use crate::transport::sender::SendersLocatorInterface;

/// `SendMessageMiddleware`.
pub struct SendMessageMiddleware {
    senders_locator: Arc<dyn SendersLocatorInterface>,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    allow_no_senders: bool,
    logger: Option<Arc<dyn LoggerInterface + Send + Sync>>,
}

impl std::fmt::Debug for SendMessageMiddleware {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendMessageMiddleware")
            .finish_non_exhaustive()
    }
}

impl SendMessageMiddleware {
    /// `new SendMessageMiddleware($sendersLocator, $eventDispatcher, $allowNoSenders)`.
    pub fn new(
        senders_locator: Arc<dyn SendersLocatorInterface>,
        event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        allow_no_senders: bool,
    ) -> Self {
        Self {
            senders_locator,
            event_dispatcher,
            allow_no_senders,
            logger: None,
        }
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Arc<dyn LoggerInterface + Send + Sync>) {
        self.logger = Some(logger);
    }
}

impl MiddlewareInterface for SendMessageMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\SendMessageMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let class = envelope.message_class().to_owned();
        let mut sent = false;

        let received = !envelope.all_of(ReceivedStamp::CLASS).is_empty();
        if received {
            // it's a received message, do not send it back
            if envelope.all_of(FlushBatchHandlersStamp::CLASS).is_empty()
                && let Some(logger) = &self.logger
            {
                logger.info(
                    "Received message {class}",
                    context([("class", Value::from(class.as_str()))]),
                );
            }
        } else {
            let senders = self.senders_locator.get_senders(&envelope)?;

            if let Some(dispatcher) = &self.event_dispatcher
                && !senders.is_empty()
            {
                let mut event = SendMessageToTransportsEvent::new(envelope, senders.clone());
                dispatcher
                    .dispatch(&mut event, None)
                    .map_err(from_dispatcher_error)?;
                envelope = event.into_envelope();
            }

            for (alias, sender) in &senders {
                if let Some(logger) = &self.logger {
                    logger.info(
                        "Sending message {class} with {alias} sender using {sender}",
                        context([
                            ("class", Value::from(class.as_str())),
                            ("alias", Value::from(alias.as_str())),
                            ("sender", Value::from(sender.class())),
                        ]),
                    );
                }
                envelope = sender.send(
                    envelope.with_stamp(SentStamp::new(sender.class(), Some(alias.clone()))),
                )?;
                sent = true;
            }

            if let Some(dispatcher) = &self.event_dispatcher
                && !senders.is_empty()
            {
                let mut event =
                    MessageSentToTransportsEvent::new(envelope.clone(), senders.clone());
                dispatcher
                    .dispatch(&mut event, None)
                    .map_err(from_dispatcher_error)?;
            }

            if !self.allow_no_senders && !sent {
                return Err(MessengerException::new(
                    ExceptionClass::NoSenderForMessage,
                    format!("No sender for message \"{class}\"."),
                )
                .into());
            }
        }

        if !sent {
            return stack.next().handle(envelope, stack);
        }

        // message should only be sent and not be handled by the next middleware
        Ok(envelope)
    }
}

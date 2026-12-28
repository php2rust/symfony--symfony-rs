//! Port of Symfony\Component\Messenger\Middleware\SendMessageMiddleware.php:
//! sends a message to its transports instead of handling it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/SendMessageMiddleware.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_log::{Context, LoggerInterface, context};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::event::{MessageSentToTransportsEvent, SendMessageToTransportsEvent};
use crate::exception::{ExceptionClass, MessengerException, Result, from_dispatcher_error};
use crate::stamp::{
    BatchStamp, FlushBatchHandlersStamp, OutboxStamp, ReceivedStamp, RedispatchStamp, SentStamp,
    TransportNamesStamp, TrustStamp, stamp_as,
};
use crate::transport::sender::{Sender, Senders, SendersLocatorInterface};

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

    fn log_sender(&self, verb: &str, class: &str, alias: &str, sender: &Sender) {
        if let Some(logger) = &self.logger {
            let mut context = alias_context(class, alias);
            context.push(("sender".to_owned(), Value::from(sender.class()).into()));
            logger.info(
                &format!("{verb} message {{class}} with {{alias}} sender using {{sender}}"),
                context,
            );
        }
    }

    fn get_outbox_senders(
        &self,
        envelope: &Envelope,
        relay_stamp: &OutboxStamp,
        class: &str,
    ) -> Result<Senders> {
        let transport_name = relay_stamp.get_transport_name();
        let senders = self.senders_locator.get_senders(
            &envelope.with_stamp(TransportNamesStamp::new([transport_name.as_str()])),
        )?;

        // any transport can receive an OutboxStamp: only the outbox of the transport it names gets the message forwarded
        if senders.is_empty()
            || senders.iter().any(|(_, sender)| {
                !sender
                    .as_outbox_sender()
                    .is_some_and(|sender| sender.can_forward(envelope))
            })
        {
            if let Some(logger) = &self.logger {
                logger.warning(
                    "Not forwarding message {class} to {alias}: it was not received from the outbox of that transport",
                    alias_context(class, transport_name),
                );
            }

            return Ok(Senders::new());
        }

        Ok(senders)
    }
}

fn alias_context(class: &str, alias: &str) -> Context {
    context([("class", Value::from(class)), ("alias", Value::from(alias))])
}

impl MiddlewareInterface for SendMessageMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\SendMessageMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let class = envelope.message_class().to_owned();
        let received_stamp = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS);
        let mut relay_stamp = None;

        let senders = if let Some(received_stamp) = &received_stamp
            && !(envelope.last(RedispatchStamp::CLASS).is_some()
                && TrustStamp::last_is_trusted(&envelope))
        {
            let outbox = envelope
                .last(OutboxStamp::CLASS)
                .and_then(|stamp| Some((stamp_as::<OutboxStamp>(&stamp)?.clone(), stamp)))
                .filter(|(outbox, _)| {
                    outbox.get_transport_name() != received_stamp.get_transport_name()
                });
            let senders = match &outbox {
                Some((outbox, _)) => self.get_outbox_senders(&envelope, outbox, &class)?,
                None => Senders::new(),
            };
            let Some((outbox, stamp)) = outbox.filter(|_| !senders.is_empty()) else {
                // it's a received message, do not send it back
                if envelope.all_of(FlushBatchHandlersStamp::CLASS).is_empty()
                    && let Some(logger) = &self.logger
                {
                    logger.info(
                        "Received message {class}",
                        context([("class", Value::from(class.as_str()))]),
                    );
                }

                return stack.next().handle(envelope, stack);
            };
            if let Some(logger) = &self.logger {
                logger.info(
                    "Forwarding message {class} from the outbox to {alias}",
                    alias_context(&class, outbox.get_transport_name()),
                );
            }
            relay_stamp = Some(stamp);
            senders
        } else {
            self.senders_locator.get_senders(&envelope)?
        };

        if senders.is_empty() {
            if !self.allow_no_senders {
                return Err(MessengerException::new(
                    ExceptionClass::NoSenderForMessage,
                    format!("No sender for message \"{class}\"."),
                )
                .into());
            }

            return stack.next().handle(envelope, stack);
        }

        // the redispatch is done once sent: transports that keep the envelope as is, like the sync one, must not trigger it again
        envelope = envelope.without_all(RedispatchStamp::CLASS);

        if let Some(dispatcher) = &self.event_dispatcher {
            let mut event = SendMessageToTransportsEvent::new(envelope, senders.clone());
            dispatcher
                .dispatch(&mut event, None)
                .map_err(from_dispatcher_error)?;
            envelope = event.into_envelope();

            // the sender tells a relayed message from a new one by this stamp
            if let Some(relay_stamp) = &relay_stamp
                && envelope
                    .last(OutboxStamp::CLASS)
                    .is_none_or(|stamp| !Arc::ptr_eq(&stamp, relay_stamp))
            {
                envelope = envelope
                    .without_all(OutboxStamp::CLASS)
                    .with([Arc::clone(relay_stamp)]);
            }
        }

        if envelope
            .last_of::<BatchStamp>(BatchStamp::CLASS)
            .is_some_and(|stamp| stamp.defer(&envelope, &senders, self.event_dispatcher.as_ref()))
        {
            for (alias, sender) in &senders {
                self.log_sender("Batching", &class, alias, sender);
                envelope = envelope.with_stamp(SentStamp::new(sender.class(), Some(alias.clone())));
            }

            return Ok(envelope);
        }

        for (alias, sender) in &senders {
            self.log_sender("Sending", &class, alias, sender);
            envelope = sender
                .send(envelope.with_stamp(SentStamp::new(sender.class(), Some(alias.clone()))))?;
        }

        if let Some(dispatcher) = &self.event_dispatcher {
            let mut event = MessageSentToTransportsEvent::new(envelope.clone(), senders);
            dispatcher
                .dispatch(&mut event, None)
                .map_err(from_dispatcher_error)?;
        }

        // message should only be sent and not be handled by the next middleware
        Ok(envelope)
    }
}

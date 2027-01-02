//! Port of Symfony\Component\Messenger\EventListener\SendFailedMessageToFailureTransportListener.php:
//! sends a rejected message to a "failure transport".
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/SendFailedMessageToFailureTransportListener.php

use std::sync::Arc;

use psr_log::{Context, ContextValue, LoggerInterface};

use super::subscriber;
use crate::container::ContainerInterface;
use crate::event::{WorkerMessageFailedEvent, WorkerMessageSkipEvent};
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::stamp::{
    DelayStamp, ReceivedStamp, RedeliveryStamp, SentToFailureTransportStamp, Stamp,
    TransportMessageIdStamp,
};
use crate::transport::sender::SenderInterface;

/// `SendFailedMessageToFailureTransportListener`.
pub struct SendFailedMessageToFailureTransportListener {
    failure_senders: Arc<dyn ContainerInterface<dyn SenderInterface>>,
    logger: Option<Arc<dyn LoggerInterface>>,
    /// The failure transport of each transport, in configuration order.
    failure_transports_by_name: Vec<(String, String)>,
}

impl std::fmt::Debug for SendFailedMessageToFailureTransportListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendFailedMessageToFailureTransportListener")
            .field(
                "failure_transports_by_name",
                &self.failure_transports_by_name,
            )
            .finish_non_exhaustive()
    }
}

impl SendFailedMessageToFailureTransportListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\SendFailedMessageToFailureTransportListener";

    /// `new SendFailedMessageToFailureTransportListener($failureSenders,
    /// $logger, $failureTransportsByName)`.
    pub fn new(
        failure_senders: Arc<dyn ContainerInterface<dyn SenderInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        failure_transports_by_name: Vec<(String, String)>,
    ) -> Self {
        Self {
            failure_senders,
            logger,
            failure_transports_by_name,
        }
    }

    /// `$this->failureTransportsByName[$name] ?? null`.
    fn failure_transport_of(&self, name: &str) -> Option<&str> {
        self.failure_transports_by_name
            .iter()
            .find(|(transport, _)| transport == name)
            .map(|(_, failure_transport)| failure_transport.as_str())
    }

    /// `onMessageFailed($event)`.
    ///
    /// # Errors
    ///
    /// What the failure sender throws.
    pub fn on_message_failed(&self, event: &mut WorkerMessageFailedEvent) -> Result<()> {
        if event.will_retry() {
            return Ok(());
        }

        let receiver_name = event.get_receiver_name().to_owned();
        if !self.failure_senders.has(&receiver_name) {
            return Ok(());
        }
        let Some(failure_sender) = self.failure_senders.get(&receiver_name) else {
            return Ok(());
        };

        let envelope = event.get_envelope();

        // avoid re-sending to the failed sender: when the envelope has
        // already been marked as sent to the failure transport of the
        // current receiver (either by a previous run or manually from a
        // subscriber that wants to opt out of the failure transport)
        if envelope
            .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
            .is_some_and(|stamp| *stamp.get_original_receiver_name() == receiver_name)
        {
            return Ok(());
        }
        if self.failure_transport_of(&receiver_name) == Some(receiver_name.as_str()) {
            return Ok(());
        }

        let envelope = envelope.with([
            Arc::new(SentToFailureTransportStamp::new(receiver_name.as_str())) as Stamp,
            Arc::new(DelayStamp::new(0)) as Stamp,
            Arc::new(RedeliveryStamp::new(0, None)) as Stamp,
        ]);

        if let Some(logger) = &self.logger {
            let context: Context = [
                (
                    "class".to_owned(),
                    ContextValue::from(envelope.get_message().class()),
                ),
                (
                    "transport".to_owned(),
                    ContextValue::from(failure_sender.class().as_str()),
                ),
            ]
            .into_iter()
            .collect();
            logger.info(
                "Rejected message {class} will be sent to the failure transport {transport}.",
                context,
            );
        }

        failure_sender.send(envelope)?;
        Ok(())
    }

    /// `onMessageSkip($event)`.
    ///
    /// # Errors
    ///
    /// What the failure sender throws; a `RuntimeException` when no failure
    /// sender takes the message back.
    pub fn on_message_skip(&self, event: &mut WorkerMessageSkipEvent) -> Result<()> {
        let mut envelope = event.get_envelope().clone();
        let mut sender_name = event.get_receiver_name().to_owned();

        let failure_transport_name = if envelope.last(SentToFailureTransportStamp::CLASS).is_some()
        {
            envelope = envelope
                .with([Arc::new(SentToFailureTransportStamp::new(sender_name.as_str())) as Stamp]);
            if self.failure_senders.has(&sender_name) {
                None
            } else {
                envelope
                    .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
                    .map(|stamp| stamp.get_transport_name().to_owned())
            }
        } else {
            Some(sender_name.clone())
        };

        // a message that was not sent to the failure transport after
        // failing, or whose original transport has no failure transport
        // anymore, goes back to the failure transport it was received from,
        // whose sender is keyed by the transports that fail to it
        if let Some(name) = failure_transport_name
            && let Some((transport_name, _)) = self
                .failure_transports_by_name
                .iter()
                .find(|(_, failure_transport)| *failure_transport == name)
        {
            sender_name.clone_from(transport_name);
        }

        let Some(sender) = self
            .failure_senders
            .has(&sender_name)
            .then(|| self.failure_senders.get(&sender_name))
            .flatten()
        else {
            return Err(MessengerException::new(
                ExceptionClass::Runtime,
                format!(
                    "Cannot requeue the skipped message because no failure sender is configured for \"{sender_name}\"."
                ),
            )
            .into());
        };

        let envelope = sender.send(envelope.with([Arc::new(DelayStamp::new(0)) as Stamp]))?;
        event.add_stamps(envelope.last(TransportMessageIdStamp::CLASS));
        Ok(())
    }
}

subscriber!(SendFailedMessageToFailureTransportListener, SendFailedMessageToFailureTransportListener::CLASS, [
    WorkerMessageFailedEvent => "onMessageFailed" => on_message_failed, -100;
    WorkerMessageSkipEvent => "onMessageSkip" => on_message_skip, -100;
]);

//! Port of Symfony\Component\Messenger\EventListener\DispatchOnFailureListener.php:
//! dispatches the failure message of a message that failed for good.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/DispatchOnFailureListener.php

use std::fmt;
use std::sync::Arc;

use psr_log::LoggerInterface;

use super::{
    SendFailedMessageForRetryListener, SendFailedMessageToFailureTransportListener, subscriber,
};
use crate::MessageBusInterface;
use crate::event::WorkerMessageFailedEvent;
use crate::failure::FailureMessageDispatcher;
use crate::stamp::{SentToFailureTransportStamp, stamp};

/// `DispatchOnFailureListener` (final).
pub struct DispatchOnFailureListener {
    bus: Arc<dyn MessageBusInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl fmt::Debug for DispatchOnFailureListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DispatchOnFailureListener")
            .finish_non_exhaustive()
    }
}

impl DispatchOnFailureListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\DispatchOnFailureListener";

    /// `new DispatchOnFailureListener($bus, $logger)`.
    pub fn new(
        bus: Arc<dyn MessageBusInterface>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self { bus, logger }
    }

    /// `onMessageFailed($event)`.
    pub fn on_message_failed(&self, event: &mut WorkerMessageFailedEvent) {
        if event.will_retry() {
            return;
        }

        if FailureMessageDispatcher::dispatch(
            &*self.bus,
            self.logger.as_deref(),
            event.get_envelope(),
            event.get_throwable(),
        ) {
            let sent = SentToFailureTransportStamp::new(event.get_receiver_name());
            event.add_stamps([stamp(sent)]);
        }
    }
}

subscriber!(DispatchOnFailureListener, DispatchOnFailureListener::CLASS, [
    WorkerMessageFailedEvent => "onMessageFailed" => on_message_failed,
        keyed 0,
        before [SendFailedMessageToFailureTransportListener::CLASS],
        after [SendFailedMessageForRetryListener::CLASS];
]);

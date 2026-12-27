//! `TraceableTransport`: records the webhooks sent through a transport.
//!
//! Upstream: symfony/webhook Server/TraceableTransport.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use symfony_remote_event::RemoteEvent;

use super::transport_interface::TransportInterface;
use crate::exception::Result;
use crate::messenger::SendWebhookMessage;
use crate::subscriber::Subscriber;

/// `final class TraceableTransport`: records the webhooks sent through a
/// transport, so that tests can check them.
pub struct TraceableTransport {
    transport: Arc<dyn TransportInterface>,
    sent_webhooks: Mutex<Vec<SendWebhookMessage>>,
}

impl fmt::Debug for TraceableTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceableTransport")
            .field("sent_webhooks", &self.sent_webhooks)
            .finish_non_exhaustive()
    }
}

/// `clone $transport`: the copy keeps the webhooks when the transport is
/// reset.
impl Clone for TraceableTransport {
    fn clone(&self) -> Self {
        Self {
            transport: Arc::clone(&self.transport),
            sent_webhooks: Mutex::new(self.get_sent_webhooks()),
        }
    }
}

impl TraceableTransport {
    /// `new TraceableTransport($transport)`.
    pub fn new(transport: Arc<dyn TransportInterface>) -> Self {
        Self {
            transport,
            sent_webhooks: Mutex::default(),
        }
    }

    /// `getSentWebhooks()`.
    pub fn get_sent_webhooks(&self) -> Vec<SendWebhookMessage> {
        self.sent_webhooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.sent_webhooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

impl TransportInterface for TraceableTransport {
    fn send(&self, subscriber: &Subscriber, event: &RemoteEvent) -> Result<()> {
        // recorded first, so that a webhook the subscriber rejects is still seen as sent
        self.sent_webhooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(SendWebhookMessage::new(subscriber.clone(), event.clone()));

        self.transport.send(subscriber, event)
    }
}

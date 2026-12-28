//! `Messenger\SendWebhookMessage` and its handler.
//!
//! Upstream: symfony/webhook Messenger/SendWebhookMessage.php Messenger/SendWebhookHandler.php

mod throwable;

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::exception::thrown;
use symfony_messenger::handler::handler_descriptor::HandlerDescriptor;
use symfony_remote_event::RemoteEvent;

pub use self::throwable::WebhookThrowable;
use crate::exception::Result;
use crate::server::TransportInterface;
use crate::subscriber::Subscriber;

/// `SendWebhookMessage`.
#[derive(Clone, Debug, PartialEq)]
pub struct SendWebhookMessage {
    subscriber: Subscriber,
    event: RemoteEvent,
}

impl SendWebhookMessage {
    /// `SendWebhookMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Webhook\\Messenger\\SendWebhookMessage";

    /// `new SendWebhookMessage($subscriber, $event)`.
    pub fn new(subscriber: Subscriber, event: RemoteEvent) -> Self {
        Self { subscriber, event }
    }

    /// `getSubscriber()`.
    pub fn get_subscriber(&self) -> &Subscriber {
        &self.subscriber
    }

    /// `getEvent()`.
    pub fn get_event(&self) -> &RemoteEvent {
        &self.event
    }
}

impl PhpObject for SendWebhookMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        // The subscriber and the event are not PHP values here.
        PhpArray::new()
    }
}

/// `SendWebhookHandler`.
#[derive(Clone)]
pub struct SendWebhookHandler {
    transport: Arc<dyn TransportInterface>,
}

impl fmt::Debug for SendWebhookHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendWebhookHandler").finish_non_exhaustive()
    }
}

impl SendWebhookHandler {
    /// `SendWebhookHandler::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Webhook\\Messenger\\SendWebhookHandler";

    /// `new SendWebhookHandler($transport)`.
    pub fn new(transport: Arc<dyn TransportInterface>) -> Self {
        Self { transport }
    }

    /// `__invoke($message)`.
    ///
    /// # Errors
    ///
    /// What the transport throws.
    pub fn invoke(&self, message: &SendWebhookMessage) -> Result<()> {
        self.transport
            .send(message.get_subscriber(), message.get_event())
    }

    /// The handler as a bus calls it. The handled result is `null`.
    pub fn descriptor(&self) -> HandlerDescriptor {
        let handler = self.clone();
        HandlerDescriptor::new(
            format!("{}::__invoke", Self::CLASS),
            Arc::new(move |arguments: &[Value]| {
                let message = arguments
                    .first()
                    .and_then(Value::as_object)
                    .and_then(|object| object.downcast_ref::<SendWebhookMessage>())
                    .ok_or_else(|| {
                        thrown(
                            "TypeError",
                            format!(
                                "{}::__invoke(): Argument #1 ($message) must be of type {}",
                                Self::CLASS,
                                SendWebhookMessage::CLASS
                            ),
                        )
                    })?;
                handler
                    .invoke(message)
                    .map(|()| Value::Null)
                    .map_err(WebhookThrowable::throwable)
            }),
            PhpArray::new(),
        )
    }
}

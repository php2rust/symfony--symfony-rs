//! The message bus the channels, `Chatter` and `Texter` dispatch to
//! (`Symfony\Component\Messenger\MessageBusInterface`): a trait here, so
//! that the crate needs symfony/messenger only with the feature
//! `messenger` ([`MessengerBus`]), as upstream has it in require-dev.
//!
//! Upstream: none

use std::sync::Arc;

use crate::Result;
use crate::message::SharedMessage;

/// `MessageBusInterface::dispatch($message)` of a notifier message.
pub trait MessageBus: Send + Sync {
    /// `dispatch($message)`.
    ///
    /// # Errors
    ///
    /// What the bus throws.
    fn dispatch(&self, message: &SharedMessage) -> Result<()>;
}

/// A shared bus.
pub type SharedBus = Arc<dyn MessageBus>;

/// A symfony/messenger bus.
#[cfg(feature = "messenger")]
pub struct MessengerBus(pub Arc<dyn symfony_messenger::MessageBusInterface>);

/// A notifier message as the message bus carries it: a PHP object of the
/// message's class, from which a handler takes the message back
/// ([`message_of`]).
#[cfg(feature = "messenger")]
#[derive(Debug)]
pub struct MessageObject(pub SharedMessage);

#[cfg(feature = "messenger")]
impl php2rs_compatibility_tools::value::PhpObject for MessageObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        self.0.properties()
    }
}

/// The notifier message a bus object carries, if it is one.
#[cfg(feature = "messenger")]
pub fn message_of(object: &php2rs_compatibility_tools::value::Object) -> Option<SharedMessage> {
    object
        .downcast_ref::<MessageObject>()
        .map(|message| message.0.clone())
}

#[cfg(feature = "messenger")]
impl MessageBus for MessengerBus {
    fn dispatch(&self, message: &SharedMessage) -> Result<()> {
        self.0
            .dispatch(Arc::new(MessageObject(message.clone())), Vec::new())
            .map(|_| ())
            .map_err(|e| {
                crate::Error::from_throwable(Box::new(
                    symfony_messenger::exception::ThrowableError(e),
                ))
            })
    }
}

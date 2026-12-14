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

#[cfg(feature = "messenger")]
impl MessageBus for MessengerBus {
    fn dispatch(&self, message: &SharedMessage) -> Result<()> {
        self.0
            .dispatch(message.clone(), Vec::new())
            .map(|_| ())
            .map_err(|e| {
                crate::Error::from_throwable(Box::new(
                    symfony_messenger::exception::ThrowableError(e),
                ))
            })
    }
}

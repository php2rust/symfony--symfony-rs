//! Port of Symfony\Component\Mailer\Event\MessageEvent.php: the event a
//! transport (or a mailer about to queue a message) dispatches before
//! sending; listeners may change the message and the envelope, or reject
//! the message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Event/MessageEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::exception::{Error, Result};
use crate::shared::{EnvelopeRef, SharedMessage};

/// `final class MessageEvent extends Event`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "MessageEvent's private queued and rejected flags"
)]
pub struct MessageEvent {
    event: Event,
    message: SharedMessage,
    envelope: EnvelopeRef,
    transport: String,
    queued: bool,
    rejected: bool,
    #[cfg(feature = "messenger")]
    stamps: Vec<symfony_messenger::stamp::Stamp>,
}

impl MessageEvent {
    /// `MessageEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Event\\MessageEvent";

    /// `new MessageEvent($message, $envelope, $transport, $queued)`.
    pub fn new(
        message: SharedMessage,
        envelope: EnvelopeRef,
        transport: impl Into<String>,
        queued: bool,
    ) -> Self {
        Self {
            event: Event::new(),
            message,
            envelope,
            transport: transport.into(),
            queued,
            rejected: false,
            #[cfg(feature = "messenger")]
            stamps: Vec::new(),
        }
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &SharedMessage {
        &self.message
    }

    /// `setMessage()`.
    pub fn set_message(&mut self, message: SharedMessage) {
        self.message = message;
    }

    /// `getEnvelope()`.
    pub fn get_envelope(&self) -> &EnvelopeRef {
        &self.envelope
    }

    /// `setEnvelope()`.
    pub fn set_envelope(&mut self, envelope: EnvelopeRef) {
        self.envelope = envelope;
    }

    /// `getTransport()`.
    pub fn get_transport(&self) -> &str {
        &self.transport
    }

    /// `isQueued()`.
    pub fn is_queued(&self) -> bool {
        self.queued
    }

    /// `isRejected()`.
    pub fn is_rejected(&self) -> bool {
        self.rejected
    }

    /// `reject()`: also stops the propagation.
    pub fn reject(&mut self) {
        self.rejected = true;
        self.event.stop_propagation();
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }

    fn not_queued(method: &str) -> Error {
        Error::logic(format!(
            "Cannot call \"{}::{method}()\" on a message that is not meant to be queued.",
            Self::CLASS
        ))
    }

    /// `addStamp()`.
    ///
    /// # Errors
    ///
    /// The `LogicException` for a message that is not queued.
    #[cfg(feature = "messenger")]
    pub fn add_stamp(&mut self, stamp: symfony_messenger::stamp::Stamp) -> Result<()> {
        if !self.queued {
            return Err(Self::not_queued("addStamp"));
        }
        self.stamps.push(stamp);
        Ok(())
    }

    /// `getStamps()`.
    ///
    /// # Errors
    ///
    /// The `LogicException` for a message that is not queued.
    #[cfg(feature = "messenger")]
    pub fn get_stamps(&self) -> Result<&[symfony_messenger::stamp::Stamp]> {
        if !self.queued {
            return Err(Self::not_queued("getStamps"));
        }
        Ok(&self.stamps)
    }

    /// `getStamps()` without the `messenger` feature: the
    /// `LogicException` for a message that is not queued, else no stamp.
    ///
    /// # Errors
    ///
    /// The `LogicException` for a message that is not queued.
    #[cfg(not(feature = "messenger"))]
    pub fn get_stamps(&self) -> Result<()> {
        if !self.queued {
            return Err(Self::not_queued("getStamps"));
        }
        Ok(())
    }
}

impl EventObject for MessageEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}

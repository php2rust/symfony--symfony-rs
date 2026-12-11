//! Port of Symfony\Component\Messenger\Event\SendMessageToTransportsEvent.php
//! and MessageSentToTransportsEvent.php: before and after a message is
//! sent to its transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Event/SendMessageToTransportsEvent.php Event/MessageSentToTransportsEvent.php

use symfony_event_dispatcher_contracts::EventObject;

use crate::Envelope;
use crate::transport::sender::Senders;

/// `SendMessageToTransportsEvent`: listeners may change the envelope.
#[derive(Clone)]
pub struct SendMessageToTransportsEvent {
    envelope: Envelope,
    senders: Senders,
}

impl SendMessageToTransportsEvent {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Event\\SendMessageToTransportsEvent";

    pub const fn new(envelope: Envelope, senders: Senders) -> Self {
        Self { envelope, senders }
    }

    pub const fn get_envelope(&self) -> &Envelope {
        &self.envelope
    }

    pub fn set_envelope(&mut self, envelope: Envelope) {
        self.envelope = envelope;
    }

    pub fn get_senders(&self) -> &Senders {
        &self.senders
    }

    pub(crate) fn into_envelope(self) -> Envelope {
        self.envelope
    }
}

impl EventObject for SendMessageToTransportsEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

/// `MessageSentToTransportsEvent`.
#[derive(Clone)]
pub struct MessageSentToTransportsEvent {
    envelope: Envelope,
    senders: Senders,
}

impl MessageSentToTransportsEvent {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Event\\MessageSentToTransportsEvent";

    pub const fn new(envelope: Envelope, senders: Senders) -> Self {
        Self { envelope, senders }
    }

    pub const fn get_envelope(&self) -> &Envelope {
        &self.envelope
    }

    pub fn get_senders(&self) -> &Senders {
        &self.senders
    }
}

impl EventObject for MessageSentToTransportsEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

//! Port of Symfony\Component\Mailer\Messenger\SendEmailMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Messenger/SendEmailMessage.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use crate::shared::{EnvelopeRef, SharedMessage};

/// `class SendEmailMessage`: a PHP object, as message buses carry
/// objects.
#[derive(Debug, Clone)]
pub struct SendEmailMessage {
    message: SharedMessage,
    envelope: Option<EnvelopeRef>,
}

impl SendEmailMessage {
    /// `SendEmailMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Messenger\\SendEmailMessage";

    /// `new SendEmailMessage($message, $envelope)`.
    pub fn new(message: SharedMessage, envelope: Option<EnvelopeRef>) -> Self {
        Self { message, envelope }
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &SharedMessage {
        &self.message
    }

    /// `getEnvelope()`.
    pub fn get_envelope(&self) -> Option<&EnvelopeRef> {
        self.envelope.as_ref()
    }
}

impl PhpObject for SendEmailMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The private properties are objects this crate keeps as Rust
    /// values: none is given as a PHP value.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Event\AhaSendDeliveryEvent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aha-send-mailer Event/AhaSendDeliveryEvent.php

use symfony_event_dispatcher_contracts::EventObject;

/// `class AhaSendDeliveryEvent`: a recipient the API refused (an
/// entry of the response's `errors`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AhaSendDeliveryEvent {
    message: String,
}

impl AhaSendDeliveryEvent {
    /// `AhaSendDeliveryEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Event\\AhaSendDeliveryEvent";

    /// `new AhaSendDeliveryEvent($message)`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn get_message(&self) -> &str {
        &self.message
    }
}

impl EventObject for AhaSendDeliveryEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

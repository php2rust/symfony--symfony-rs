//! Port of Symfony\Component\Mailer\Bridge\Postmark\Event\PostmarkDeliveryEvent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postmark-mailer Event/PostmarkDeliveryEvent.php

use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::header::Headers;

/// `class PostmarkDeliveryEvent`: a delivery issue the API transport
/// handles silently (an inactive recipient).
#[derive(Debug, Clone)]
pub struct PostmarkDeliveryEvent {
    message: String,
    error_code: i64,
    headers: Headers,
}

impl PostmarkDeliveryEvent {
    /// `PostmarkDeliveryEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Event\\PostmarkDeliveryEvent";

    /// `new PostmarkDeliveryEvent($message, $errorCode, $headers)`.
    #[must_use]
    pub fn new(message: impl Into<String>, error_code: i64, headers: Headers) -> Self {
        Self {
            message: message.into(),
            error_code,
            headers,
        }
    }

    /// `getErrorCode()`.
    #[must_use]
    pub const fn get_error_code(&self) -> i64 {
        self.error_code
    }

    /// `getHeaders()`.
    #[must_use]
    pub const fn get_headers(&self) -> &Headers {
        &self.headers
    }

    /// `getMessage()`.
    #[must_use]
    pub fn get_message(&self) -> &str {
        &self.message
    }

    /// `getMessageId()`.
    ///
    /// # Errors
    ///
    /// When the `Message-ID` header cannot be rendered.
    pub fn get_message_id(&self) -> symfony_mime::Result<Option<Vec<u8>>> {
        self.headers
            .get("Message-ID")
            .map(symfony_mime::header::Header::get_body_as_string)
            .transpose()
    }
}

impl EventObject for PostmarkDeliveryEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

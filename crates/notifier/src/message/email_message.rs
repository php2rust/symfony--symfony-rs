//! Port of symfony/notifier Message/EmailMessage.php (feature `mailer`).
//!
//! `fromNotification()` makes a plain `Email`: the branch PHP takes when
//! symfony/twig-bridge's `NotificationEmail` class does not exist, as in
//! this package's own dependencies.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Message/EmailMessage.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
use symfony_mailer::shared::{EnvelopeRef, SharedMessage as MailerMessage};
use symfony_mime::Email;
use symfony_mime::header::HeaderBody;
use symfony_mime::part::Body;

use super::{Field, MessageInterface, SharedOptions};
use crate::notification::SharedNotification;
use crate::recipient::RecipientInterface;
use crate::{Error, Result};

/// `class EmailMessage implements MessageInterface,
/// FromNotificationInterface`.
#[derive(Debug)]
pub struct EmailMessage {
    message: MailerMessage,
    envelope: Field<Option<EnvelopeRef>>,
    notification: Option<SharedNotification>,
}

impl EmailMessage {
    /// `EmailMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Message\\EmailMessage";

    /// `new EmailMessage($message, $envelope)`.
    pub fn new(message: MailerMessage, envelope: Option<EnvelopeRef>) -> Self {
        Self {
            message,
            envelope: Field::new(envelope),
            notification: None,
        }
    }

    /// `EmailMessage::fromNotification($notification, $recipient)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty e-mail address; a
    /// `TypeError` when the recipient is no `EmailRecipientInterface`.
    pub fn from_notification(
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
    ) -> Result<Self> {
        let Some(address) = recipient.email() else {
            return Err(Error::other(
                vec![
                    "TypeError".to_owned(),
                    "Error".to_owned(),
                    "Throwable".to_owned(),
                ],
                format!(
                    "{}::fromNotification(): Argument #2 ($recipient) must be of type Symfony\\Component\\Notifier\\Recipient\\EmailRecipientInterface, {} given",
                    Self::CLASS,
                    recipient.class()
                ),
            ));
        };
        if address.is_empty() {
            return Err(Error::invalid_argument(format!(
                "\"{}\" needs an email, it cannot be empty.",
                Self::CLASS
            )));
        }
        let mut email = Email::new(None, None);
        let content = notification.get_content();
        let text = if content.is_empty() {
            notification.get_subject()
        } else {
            content
        };
        email
            .to([address.as_str()])
            .and_then(|e| e.subject(notification.get_subject()))
            .and_then(|e| e.text(Some(Body::String(text.into_bytes())), "utf-8"))
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        Ok(Self {
            message: MailerMessage::new(email),
            envelope: Field::new(None),
            notification: Some(notification.clone()),
        })
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &MailerMessage {
        &self.message
    }

    /// `getEnvelope()`.
    pub fn get_envelope(&self) -> Option<EnvelopeRef> {
        self.envelope.get()
    }

    /// `envelope($envelope)`.
    pub fn set_envelope(&self, envelope: EnvelopeRef) -> &Self {
        self.envelope.set(Some(envelope));
        self
    }

    /// `transport($transport)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when the message is no `Email`.
    pub fn set_transport(&self, transport: Option<&str>) -> Result<&Self> {
        if !self.message.is_email() {
            return Err(Error::logic(
                "Cannot set a Transport on a RawMessage instance.",
            ));
        }
        if let Some(transport) = transport {
            self.message
                .with_headers_mut(|headers| {
                    headers
                        .add_text_header("X-Transport", transport)
                        .map(|_| ())
                })
                .transpose()
                .map_err(|e| Error::from_throwable(Box::new(e)))?;
        }
        Ok(self)
    }
}

impl MessageInterface for EmailMessage {
    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn subject(&self) -> String {
        String::new()
    }

    fn options(&self) -> Option<SharedOptions> {
        None
    }

    fn transport(&self) -> Option<String> {
        if !self.message.is_email() {
            return None;
        }
        self.message
            .with_headers(|headers| match headers.get_header_body("X-Transport") {
                Some(HeaderBody::Text(text)) => Some(String::from_utf8_lossy(&text).into_owned()),
                _ => None,
            })
            .flatten()
    }

    fn notification(&self) -> Option<Option<SharedNotification>> {
        Some(self.notification.clone())
    }
}

impl PhpObject for EmailMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

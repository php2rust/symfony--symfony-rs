//! Port of symfony/notifier Channel/EmailChannel.php (feature `mailer`).
//!
//! The message bus is [`EmailBus`]: what dispatches a
//! `SendEmailMessage($message, $envelope)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Channel/EmailChannel.php

use std::sync::Arc;

use symfony_mailer::shared::{EnvelopeRef, SharedMessage as MailerMessage};
use symfony_mailer::transport::SharedTransport as MailerTransport;
use symfony_mime::address::{Address, AddressArg};

use super::ChannelInterface;
use crate::message::EmailMessage;
use crate::notification::{Notification, SharedNotification};
use crate::recipient::RecipientInterface;
use crate::{Error, Result};

/// `$bus->dispatch(new SendEmailMessage($message, $envelope))`.
pub trait EmailBus: Send + Sync {
    /// Dispatches the e-mail.
    ///
    /// # Errors
    ///
    /// What the bus throws.
    fn dispatch(&self, message: &MailerMessage, envelope: Option<&EnvelopeRef>) -> Result<()>;
}

/// `string|Address|null $from`.
#[derive(Debug, Clone)]
enum From {
    String(String),
    Address(Address),
}

/// `class EmailChannel implements ChannelInterface`.
pub struct EmailChannel {
    transport: Option<MailerTransport>,
    bus: Option<Arc<dyn EmailBus>>,
    from: Option<From>,
    envelope: Option<EnvelopeRef>,
}

impl EmailChannel {
    /// `EmailChannel::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Channel\\EmailChannel";

    /// `new EmailChannel($transport, $bus, $from, $envelope)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when the transport and the bus are both `None`.
    pub fn new(
        transport: Option<MailerTransport>,
        bus: Option<Arc<dyn EmailBus>>,
        from: Option<&str>,
        envelope: Option<EnvelopeRef>,
    ) -> Result<Self> {
        if transport.is_none() && bus.is_none() {
            return Err(Error::logic(format!(
                "\"{}\" needs a Transport or a Bus but both cannot be \"null\".",
                Self::CLASS
            )));
        }
        let from = match from.filter(|f| !f.is_empty()) {
            Some(from) => Some(From::String(from.to_owned())),
            None => envelope
                .as_ref()
                .and_then(|e| e.lock().get_sender().ok())
                .map(From::Address),
        };
        Ok(Self {
            transport,
            bus,
            from,
            envelope,
        })
    }
}

fn mime_error(error: symfony_mime::exception::Error) -> Error {
    Error::from_throwable(Box::new(error))
}

impl ChannelInterface for EmailChannel {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn notify(
        &self,
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
        transport_name: Option<&str>,
    ) -> Result<()> {
        let from_hooks = notification
            .hooks()
            .and_then(|h| h.as_email_message(notification, recipient, transport_name))
            .transpose()?
            .flatten();
        let message = match from_hooks {
            Some(message) => message,
            None => EmailMessage::from_notification(notification, recipient)?,
        };
        let email = message.get_message();
        let missing_from = email
            .with_email_mut(|e| e.get_from().is_empty())
            .unwrap_or(false);
        if missing_from {
            let Some(from) = &self.from else {
                return Err(Error::logic(format!(
                    "To send the \"{}\" notification by email, you must configure a \"from\" header by either setting a \"From\" header in the global \"headers\" or a sender in the global \"envelope\" of the mailer configuration or by setting a \"from\" header in the \"asEmailMessage()\" method.",
                    notification.class()
                )));
            };
            let arg: AddressArg = match from {
                From::String(s) => s.as_str().into(),
                From::Address(a) => a.clone().into(),
            };
            email
                .with_email_mut(|e| e.from([arg]).map(|_| ()))
                .transpose()
                .map_err(mime_error)?;
        }
        let missing_to = email
            .with_email_mut(|e| e.get_to().is_empty())
            .unwrap_or(false);
        if missing_to {
            let to = recipient.email().unwrap_or_default();
            email
                .with_email_mut(|e| e.to([to.as_str()]).map(|_| ()))
                .transpose()
                .map_err(mime_error)?;
        }
        if let Some(envelope) = &self.envelope {
            message.set_envelope(envelope.clone());
        }
        if transport_name.is_some() {
            message.set_transport(transport_name)?;
        }
        let envelope = message.get_envelope();
        match (&self.bus, &self.transport) {
            (Some(bus), _) => bus.dispatch(email, envelope.as_ref()),
            (None, Some(transport)) => transport
                .send(email, envelope.as_ref())
                .map(|_| ())
                .map_err(|e| Error::from_throwable(Box::new(e))),
            (None, None) => Ok(()),
        }
    }

    fn supports(&self, _notification: &Notification, recipient: &dyn RecipientInterface) -> bool {
        recipient.email().is_some()
    }
}

//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Transport\MailerSendSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer-send-mailer Transport/MailerSendSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::Headers;

use super::mailer_send_api_transport::tags;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Transport\\MailerSendSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class MailerSendSmtpTransport extends EsmtpTransport`.
    MailerSendSmtpTransport, own_send
}

impl MailerSendSmtpTransport {
    /// `new MailerSendSmtpTransport($username, $password, $dispatcher,
    /// $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.mailersend.net",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }

    /// `addMailerSendHeaders($message)` (private; public here for upstream's
    /// `ReflectionMethod` tests): the tags become one
    /// `X-MailerSend-Tags` header.
    ///
    /// # Errors
    ///
    /// When the message has more than 5 tags, or the header cannot be added.
    pub fn add_mailer_send_headers(headers: &mut Headers) -> Result<()> {
        let tags = tags(headers)?;
        if tags.is_empty() {
            return Ok(());
        }

        headers.remove("X-Tag");
        headers.add_text_header("X-MailerSend-Tags", tags.join(&b","[..]))?;

        Ok(())
    }
}

impl TransportInterface for MailerSendSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// `MailerSend` headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_mailer_send_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

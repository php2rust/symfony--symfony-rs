//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Transport\MailjetSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-mailer Transport/MailjetSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::Headers;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Transport\\MailjetSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `class MailjetSmtpTransport extends EsmtpTransport`.
    MailjetSmtpTransport, own_send
}

impl MailjetSmtpTransport {
    /// `new MailjetSmtpTransport($username, $password, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "in-v3.mailjet.com",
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

    /// `addMailjetHeaders($message)` (private; public here for upstream's
    /// `ReflectionMethod` tests): a tracking header becomes
    /// `X-Mailjet-Track*` headers.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_mailjet_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        TrackingHeader::replace_with_native(
            headers,
            ("X-Mailjet-TrackOpen", ["1", "0"]),
            ("X-Mailjet-TrackClick", ["1", "0"]),
        )
    }
}

impl TransportInterface for MailjetSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// Mailjet headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_mailjet_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

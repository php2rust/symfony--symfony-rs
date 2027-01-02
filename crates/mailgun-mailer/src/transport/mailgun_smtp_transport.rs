//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Transport\MailgunSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailgun-mailer Transport/MailgunSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};

use super::{add_mailgun_headers, add_tracking_headers};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Transport\\MailgunSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `class MailgunSmtpTransport extends EsmtpTransport`.
    MailgunSmtpTransport, own_send
}

impl MailgunSmtpTransport {
    /// `new MailgunSmtpTransport($username, $password, $region,
    /// $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        region: Option<&str>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        // 'us' !== ($region ?: 'us')
        let host = match region.filter(|r| !r.is_empty() && *r != "0") {
            Some(region) if region != "us" => format!("smtp.{region}.mailgun.org"),
            _ => "smtp.mailgun.org".to_owned(),
        };
        let esmtp = EsmtpTransport::new(&host, 587, Some(false), dispatcher, logger, None, None)
            .with_class(CLASS)
            .with_tracking_headers(add_tracking_headers);
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }
}

impl TransportInterface for MailgunSmtpTransport {
    /// `MailgunHeadersTrait::send()`: a `Message` is cloned and gets the
    /// Mailgun headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message.with_headers_mut(add_mailgun_headers).transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

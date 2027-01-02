//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Transport\MandrillSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailchimp-mailer Transport/MandrillSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};

use super::{add_mandrill_headers, add_tracking_headers};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Transport\\MandrillSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `class MandrillSmtpTransport extends EsmtpTransport`.
    MandrillSmtpTransport, own_send
}

impl MandrillSmtpTransport {
    /// `new MandrillSmtpTransport($username, $password, $dispatcher,
    /// $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.mandrillapp.com",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS)
        .with_tracking_headers(add_tracking_headers);
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }
}

impl TransportInterface for MandrillSmtpTransport {
    /// `MandrillHeadersTrait::send()`: a `Message` is cloned and gets the
    /// Mandrill headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message.with_headers_mut(add_mandrill_headers).transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

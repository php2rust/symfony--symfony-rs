//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Transport\MailerSendSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer-send-mailer Transport/MailerSendSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

symfony_mailer::esmtp_subclass! {
    /// `final class MailerSendSmtpTransport extends EsmtpTransport`.
    MailerSendSmtpTransport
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
        );
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }
}

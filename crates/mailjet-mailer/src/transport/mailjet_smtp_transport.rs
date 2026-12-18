//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Transport\MailjetSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-mailer Transport/MailjetSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

symfony_mailer::esmtp_subclass! {
    /// `class MailjetSmtpTransport extends EsmtpTransport`.
    MailjetSmtpTransport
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
        );
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }
}

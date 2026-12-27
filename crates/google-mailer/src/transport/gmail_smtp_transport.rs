//! Port of Symfony\Component\Mailer\Bridge\Google\Transport\GmailSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-mailer Transport/GmailSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Google\\Transport\\GmailSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `class GmailSmtpTransport extends EsmtpTransport`.
    GmailSmtpTransport
}

impl GmailSmtpTransport {
    /// `new GmailSmtpTransport($username, $password, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.gmail.com",
            465,
            Some(true),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }
}

//! Port of Symfony\Component\Mailer\Bridge\Mailomat\Transport\MailomatSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailomat-mailer Transport/MailomatSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Transport\\MailomatSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class MailomatSmtpTransport extends EsmtpTransport`.
    MailomatSmtpTransport
}

impl MailomatSmtpTransport {
    /// `new MailomatSmtpTransport($username, $password, $dispatcher,
    /// $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.mailomat.cloud",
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
}

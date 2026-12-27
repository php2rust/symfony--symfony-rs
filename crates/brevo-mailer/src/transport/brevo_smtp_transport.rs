//! Port of Symfony\Component\Mailer\Bridge\Brevo\Transport\BrevoSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-mailer Transport/BrevoSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Transport\\BrevoSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class BrevoSmtpTransport extends EsmtpTransport`.
    BrevoSmtpTransport
}

impl BrevoSmtpTransport {
    /// `new BrevoSmtpTransport($username, $password, $dispatcher, $logger,
    /// $port)`: port 465 when there is none.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        port: Option<i64>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp-relay.brevo.com",
            port.unwrap_or(465),
            None,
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

//! Port of Symfony\Component\Mailer\Bridge\Sweego\Transport\SweegoSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-mailer Transport/SweegoSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Transport\\SweegoSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class SweegoSmtpTransport extends EsmtpTransport`.
    SweegoSmtpTransport
}

impl SweegoSmtpTransport {
    /// `new SweegoSmtpTransport($host, $port, $login, $password,
    /// $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        host: &str,
        port: i64,
        login: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(host, port, Some(true), dispatcher, logger, None, None)
            .with_class(CLASS);
        esmtp.set_username(login);
        esmtp.set_password(password);
        Self { esmtp }
    }
}

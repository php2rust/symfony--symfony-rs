//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Transport\TurboSmtpSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/turbo-smtp-mailer Transport/TurboSmtpSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Transport\\TurboSmtpSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class TurboSmtpSmtpTransport extends EsmtpTransport`.
    TurboSmtpSmtpTransport
}

impl TurboSmtpSmtpTransport {
    /// `new TurboSmtpSmtpTransport($host, $username, $password, $dispatcher,
    /// $logger)`.
    #[must_use]
    pub fn new(
        host: &str,
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(host, 587, Some(false), dispatcher, logger, None, None)
            .with_class(CLASS);
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }
}

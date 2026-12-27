//! Port of Symfony\Component\Mailer\Bridge\MailKite\Transport\MailKiteSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mail-kite-mailer Transport/MailKiteSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MailKite\\Transport\\MailKiteSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class MailKiteSmtpTransport extends EsmtpTransport`.
    MailKiteSmtpTransport
}

impl MailKiteSmtpTransport {
    /// `new MailKiteSmtpTransport($key, $tls, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        key: &str,
        tls: bool,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.mailkite.dev",
            if tls { 465 } else { 587 },
            Some(tls),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        esmtp.set_require_tls(true);

        // The relay authenticates on the API key alone and ignores the username
        esmtp.set_username("mailkite");
        esmtp.set_password(key);
        Self { esmtp }
    }
}

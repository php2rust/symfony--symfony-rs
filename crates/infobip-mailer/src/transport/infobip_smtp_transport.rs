//! Port of Symfony\Component\Mailer\Bridge\Infobip\Transport\InfobipSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/infobip-mailer Transport/InfobipSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

symfony_mailer::esmtp_subclass! {
    /// `final class InfobipSmtpTransport extends EsmtpTransport`.
    InfobipSmtpTransport
}

impl InfobipSmtpTransport {
    /// `new InfobipSmtpTransport($key, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        key: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp-api.infobip.com",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        );
        esmtp.set_require_tls(true);
        esmtp.set_username("App");
        esmtp.set_password(key);
        Self { esmtp }
    }
}

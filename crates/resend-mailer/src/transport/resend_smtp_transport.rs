//! Port of Symfony\Component\Mailer\Bridge\Resend\Transport\ResendSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/resend-mailer Transport/ResendSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Resend\\Transport\\ResendSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class ResendSmtpTransport extends EsmtpTransport`.
    ResendSmtpTransport
}

impl ResendSmtpTransport {
    /// `new ResendSmtpTransport($password, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.resend.com",
            465,
            Some(true),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        esmtp.set_username("resend");
        esmtp.set_password(password);
        Self { esmtp }
    }
}

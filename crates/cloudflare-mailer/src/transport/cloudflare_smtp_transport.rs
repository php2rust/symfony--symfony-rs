//! Port of Symfony\Component\Mailer\Bridge\Cloudflare\Transport\CloudflareSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cloudflare-mailer Transport/CloudflareSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Cloudflare\\Transport\\CloudflareSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class CloudflareSmtpTransport extends EsmtpTransport`.
    CloudflareSmtpTransport
}

impl CloudflareSmtpTransport {
    /// `new CloudflareSmtpTransport($apiToken, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        api_token: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.mx.cloudflare.net",
            465,
            Some(true),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        // Cloudflare requires literal value `api_token` as username.
        esmtp.set_username("api_token");
        esmtp.set_password(api_token);
        Self { esmtp }
    }
}

//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Transport\ScalewaySmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scaleway-mailer Transport/ScalewaySmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Transport\\ScalewaySmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class ScalewaySmtpTransport extends EsmtpTransport`.
    ScalewaySmtpTransport
}

impl ScalewaySmtpTransport {
    /// `new ScalewaySmtpTransport($projectId, $token, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        project_id: &str,
        token: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.tem.scw.cloud",
            465,
            Some(true),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        esmtp.set_username(project_id);
        esmtp.set_password(token);
        Self { esmtp }
    }
}

//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Transport\MailjetSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-mailer Transport/MailjetSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mime::header::Headers;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Transport\\MailjetSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `class MailjetSmtpTransport extends EsmtpTransport`.
    MailjetSmtpTransport
}

impl MailjetSmtpTransport {
    /// `new MailjetSmtpTransport($username, $password, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "in-v3.mailjet.com",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS)
        .with_tracking_headers(Self::add_tracking_headers);
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }

    /// `addTrackingHeaders($headers)` (protected; public here for upstream's
    /// `ReflectionMethod` tests): a tracking header becomes
    /// `X-Mailjet-Track*` headers.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_tracking_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        TrackingHeader::replace_with_native(
            headers,
            ("X-Mailjet-TrackOpen", ["1", "0"]),
            ("X-Mailjet-TrackClick", ["1", "0"]),
        )
    }
}

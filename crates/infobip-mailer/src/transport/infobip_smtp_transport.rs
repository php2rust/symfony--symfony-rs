//! Port of Symfony\Component\Mailer\Bridge\Infobip\Transport\InfobipSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/infobip-mailer Transport/InfobipSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::Headers;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Infobip\\Transport\\InfobipSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class InfobipSmtpTransport extends EsmtpTransport`.
    InfobipSmtpTransport, own_send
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
        )
        .with_class(CLASS);
        esmtp.set_require_tls(true);
        esmtp.set_username("App");
        esmtp.set_password(key);
        Self { esmtp }
    }

    /// `addInfobipHeaders($message)` (private; public here for upstream's
    /// `ReflectionMethod` tests): a tracking header becomes
    /// `X-Infobip-Track*` headers.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_infobip_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        TrackingHeader::replace_with_native(
            headers,
            ("X-Infobip-TrackOpens", ["true", "false"]),
            ("X-Infobip-TrackClicks", ["true", "false"]),
        )
    }
}

impl TransportInterface for InfobipSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// Infobip headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_infobip_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

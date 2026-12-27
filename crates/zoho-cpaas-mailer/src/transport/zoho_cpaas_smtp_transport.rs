//! Port of Symfony\Component\Mailer\Bridge\ZohoCpaas\Transport\ZohoCpaasSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zoho-cpaas-mailer Transport/ZohoCpaasSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::Headers;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\ZohoCpaas\\Transport\\ZohoCpaasSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class ZohoCpaasSmtpTransport extends EsmtpTransport`.
    ZohoCpaasSmtpTransport,
    own_send
}

/// `$host`, `$port` and `$tls` of [`ZohoCpaasSmtpTransport::new`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Server<'a> {
    /// `smtp.zeptomail.com` when there is none.
    pub host: Option<&'a str>,
    /// Without a port, implicit TLS uses port 465 and STARTTLS port 587, as
    /// documented by Zoho.
    pub port: Option<i64>,
    /// When it is not set, the port decides: 465 uses implicit TLS and every
    /// other port uses STARTTLS.
    pub tls: Option<bool>,
}

impl ZohoCpaasSmtpTransport {
    /// `new ZohoCpaasSmtpTransport($username, $password, $host, $port, $tls,
    /// $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        server: Server<'_>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let default_port = if server.tls == Some(true) { 465 } else { 587 };
        let esmtp = EsmtpTransport::new(
            server.host.unwrap_or("smtp.zeptomail.com"),
            server.port.unwrap_or(default_port),
            server.tls,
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

    /// `addTrackingHeaders($headers)` (private; public here for upstream's
    /// `ReflectionMethod` tests): an explicit `X-TM-*-TRACK` header wins over
    /// the generic one.
    ///
    /// See <https://www.zoho.com/cpaas/help/email-tracking.html>.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_tracking_headers(headers: &mut Headers) -> Result<()> {
        TrackingHeader::replace_with_native(
            headers,
            ("X-TM-OPEN-TRACK", ["true", "false"]),
            ("X-TM-CLICK-TRACK", ["true", "false"]),
        )?;
        Ok(())
    }
}

impl TransportInterface for ZohoCpaasSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// tracking headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_tracking_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

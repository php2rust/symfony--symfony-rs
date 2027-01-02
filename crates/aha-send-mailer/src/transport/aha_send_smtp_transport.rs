//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Transport\AhaSendSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aha-send-mailer Transport/AhaSendSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::{TagHeader, TrackingHeader};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, Headers};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Transport\\AhaSendSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `class AhaSendSmtpTransport extends EsmtpTransport`.
    AhaSendSmtpTransport, own_send
}

/// `parseMessageId($mtaResult)`: keep the Message-ID header as the
/// message id, since `AhaSend` reports that header in its webhooks.
fn parse_message_id(_mta_result: &[u8]) -> String {
    String::new()
}

impl AhaSendSmtpTransport {
    /// `new AhaSendSmtpTransport($username, $password, $dispatcher,
    /// $logger)`.
    #[must_use]
    pub fn new(
        username: &str,
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "send.ahasend.com",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS)
        .with_tracking_headers(Self::add_tracking_headers)
        .with_message_id_parser(parse_message_id);
        esmtp.set_require_tls(true);
        esmtp.set_username(username);
        esmtp.set_password(password);
        Self { esmtp }
    }

    /// `addTrackingHeaders($headers)` (protected; public here for upstream's
    /// `ReflectionMethod` tests): an explicit `AhaSend-Track-*` header wins over
    /// the generic one.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_tracking_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        TrackingHeader::replace_with_native(
            headers,
            ("AhaSend-Track-Opens", ["true", "false"]),
            ("AhaSend-Track-Clicks", ["true", "false"]),
        )
    }

    /// `addAhaSendHeaders($message)` (private; public here for upstream's
    /// `ReflectionMethod` tests): the tags become one `AhaSend-Tags`
    /// header.
    ///
    /// # Errors
    ///
    /// When the header cannot be added.
    pub fn add_aha_send_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        let mut tags = Vec::new();
        let mut names = Vec::new();
        for (name, header) in headers.all() {
            if TagHeader::is(header) {
                if let Header::Unstructured(header) = header {
                    tags.push(header.get_value().to_vec());
                }
                names.push(name.to_owned());
            }
        }
        for name in names {
            headers.remove(&name);
        }
        if !tags.is_empty() {
            headers.add_text_header("AhaSend-Tags", tags.join(&b","[..]))?;
        }

        Ok(())
    }
}

impl TransportInterface for AhaSendSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// `AhaSend` headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_aha_send_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

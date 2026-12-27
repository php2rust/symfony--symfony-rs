//! Port of Symfony\Component\Mailer\Bridge\MailPace\Transport\MailPaceSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mail-pace-mailer Transport/MailPaceSmtpTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::TagHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody, Headers};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MailPace\\Transport\\MailPaceSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class MailPaceSmtpTransport extends EsmtpTransport`.
    MailPaceSmtpTransport, own_send
}

impl MailPaceSmtpTransport {
    /// `new MailPaceSmtpTransport($id, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        id: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "smtp.mailpace.com",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        esmtp.set_require_tls(true);
        esmtp.set_username(id);
        esmtp.set_password(id);
        Self { esmtp }
    }

    /// `addMailPaceHeaders($message)` (private; public here for
    /// upstream's `ReflectionMethod` tests): the tags become one
    /// `X-MailPace-Tags` header.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_mail_pace_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        // the generator of all() walks a copy of the headers
        let tags: Vec<(String, Vec<u8>)> = headers
            .all()
            .filter(|(_, header)| TagHeader::is(header))
            .map(|(name, header)| {
                let value = match header {
                    Header::Unstructured(h) => h.get_value().to_vec(),
                    _ => Vec::new(),
                };
                (name.to_owned(), value)
            })
            .collect();
        for (name, value) in tags {
            let existing = headers.get("X-MailPace-Tags").map(Header::get_body);
            if let Some(existing) = existing {
                let mut joined = match existing {
                    HeaderBody::Text(text) => text,
                    _ => Vec::new(),
                };
                joined.extend_from_slice(b", ");
                joined.extend_from_slice(&value);
                headers.remove("X-MailPace-Tags");
                headers.add_text_header("X-MailPace-Tags", joined)?;
            } else {
                headers.add_text_header("X-MailPace-Tags", value)?;
            }
            headers.remove(&name);
        }

        Ok(())
    }
}

impl TransportInterface for MailPaceSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and its tags are
    /// turned into the `X-MailPace-Tags` header first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_mail_pace_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

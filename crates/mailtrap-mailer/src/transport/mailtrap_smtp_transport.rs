//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Transport\MailtrapSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailtrap-mailer Transport/MailtrapSmtpTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::api_support::string;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, Headers};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Transport\\MailtrapSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `final class MailtrapSmtpTransport extends EsmtpTransport`.
    MailtrapSmtpTransport, own_send
}

impl MailtrapSmtpTransport {
    /// `new MailtrapSmtpTransport($password, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        password: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let esmtp = EsmtpTransport::new(
            "live.smtp.mailtrap.io",
            587,
            Some(false),
            dispatcher,
            logger,
            None,
            None,
        )
        .with_class(CLASS);
        esmtp.set_require_tls(true);
        esmtp.set_username("api");
        esmtp.set_password(password);
        Self { esmtp }
    }

    /// `addMailtrapHeaders($message)` (private; public here for upstream's
    /// `ReflectionMethod` tests): the tag becomes the `X-MT-Category`
    /// header and the metadata one `X-MT-Custom-Variables` JSON header.
    ///
    /// # Errors
    ///
    /// A `TransportException` for a second tag, or when a header cannot be
    /// added.
    pub fn add_mailtrap_headers(headers: &mut Headers) -> Result<()> {
        // the generator of all() walks a copy of the headers
        let walked: Vec<(String, Header)> = headers
            .all()
            .map(|(name, header)| (name.to_owned(), header.clone()))
            .collect();

        let mut custom_variables = PhpArray::new();
        for (name, header) in walked {
            let value = match &header {
                Header::Unstructured(h) => h.get_value().to_vec(),
                _ => Vec::new(),
            };
            if TagHeader::is(&header) {
                if headers.has("X-MT-Category") {
                    return Err(Error::transport(
                        "Mailtrap only allows a single category per email.",
                    ));
                }
                headers.add_text_header("X-MT-Category", value.clone())?;
                headers.remove(&name);
            }
            if let Some(key) = MetadataHeader::get_key(&header) {
                custom_variables.insert(key, string(value));
                headers.remove(&name);
            }
        }

        if !custom_variables.is_empty() {
            // json_encode($customVariables): an array of strings always encodes
            let encoded = json::encode(&Value::Array(custom_variables), 0, 512)
                .ok()
                .and_then(|encoded| encoded.json)
                .unwrap_or_default();
            headers.add_text_header("X-MT-Custom-Variables", encoded)?;
        }

        Ok(())
    }
}

impl TransportInterface for MailtrapSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// Mailtrap headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_mailtrap_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }

    symfony_mailer::esmtp_subclass!(@inherited);
}

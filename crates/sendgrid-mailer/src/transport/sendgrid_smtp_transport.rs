//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Transport\SendgridSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer Transport/SendgridSmtpTransport.php

use std::sync::Arc;

use php_value::json::JSON_UNESCAPED_SLASHES;
use php_value::{PhpArray, Value, json};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::Headers;

use crate::header::SuppressionGroupHeader;

symfony_mailer::esmtp_subclass! {
    /// `class SendgridSmtpTransport extends EsmtpTransport`.
    SendgridSmtpTransport, own_send
}

impl SendgridSmtpTransport {
    /// `new SendgridSmtpTransport($key, $dispatcher, $logger, $region)`.
    #[must_use]
    pub fn new(
        key: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        region: Option<&str>,
    ) -> Self {
        let host = match region {
            Some(region) if region != "global" => format!("smtp.{region}.sendgrid.net"),
            _ => "smtp.sendgrid.net".to_owned(),
        };
        let esmtp = EsmtpTransport::new(&host, 465, Some(true), dispatcher, logger, None, None);
        esmtp.set_username("apikey");
        esmtp.set_password(key);
        Self { esmtp }
    }

    /// `addSendgridHeaders($message)` (private; public here for upstream's
    /// `ReflectionMethod` tests): the suppression group becomes the
    /// `X-SMTPAPI` JSON header.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_sendgrid_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        if headers.has("X-SMTPAPI") {
            return Ok(());
        }

        let Some(header) = headers
            .all()
            .map(|(_, header)| header)
            .find(|header| SuppressionGroupHeader::is(header))
        else {
            return Ok(());
        };

        let mut asm = PhpArray::new();
        asm.insert(
            "group_id",
            SuppressionGroupHeader::get_group_id(header).map_or(Value::Null, Value::from),
        );
        let groups_to_display = SuppressionGroupHeader::get_groups_to_display(header);
        if !groups_to_display.is_empty() {
            asm.insert("groups_to_display", Value::Array(groups_to_display));
        }
        let mut payload = PhpArray::new();
        payload.insert("asm", Value::Array(asm));

        // json_encode($payload, \JSON_UNESCAPED_SLASHES): integers always encode
        let encoded = json::encode(&Value::Array(payload), JSON_UNESCAPED_SLASHES, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        headers.add_text_header("X-SMTPAPI", encoded)?;
        headers.remove("X-Sendgrid-SuppressionGroup");

        Ok(())
    }
}

impl TransportInterface for SendgridSmtpTransport {
    /// `send($message, $envelope)`: a `Message` is cloned and gets the
    /// Sendgrid headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if message.is_message() {
            let message = message.clone_message();
            message
                .with_headers_mut(Self::add_sendgrid_headers)
                .transpose()?;
            return self.esmtp.send(&message, envelope);
        }

        self.esmtp.send(message, envelope)
    }
}

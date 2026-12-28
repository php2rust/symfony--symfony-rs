//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Transport\SendgridSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer Transport/SendgridSmtpTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::JSON_UNESCAPED_SLASHES;
use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::Headers;

use crate::header::SuppressionGroupHeader;

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Transport\\SendgridSmtpTransport";

symfony_mailer::esmtp_subclass! {
    /// `class SendgridSmtpTransport extends EsmtpTransport`.
    SendgridSmtpTransport, own_send
}

/// `['settings' => $settings]`: one entry of `filters`.
fn filter(settings: PhpArray) -> Value {
    let mut filter = PhpArray::new();
    filter.insert("settings", Value::Array(settings));
    Value::Array(filter)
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
        let esmtp = EsmtpTransport::new(&host, 465, Some(true), dispatcher, logger, None, None)
            .with_class(CLASS);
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
        // an explicit X-SMTPAPI header wins over the generated one
        if headers.has("X-SMTPAPI") {
            return Ok(());
        }

        let mut payload = PhpArray::new();
        for (_, header) in headers.all() {
            if SuppressionGroupHeader::is(header) {
                let mut asm = PhpArray::new();
                asm.insert(
                    "group_id",
                    SuppressionGroupHeader::get_group_id(header).map_or(Value::Null, Value::from),
                );
                let groups_to_display = SuppressionGroupHeader::get_groups_to_display(header);
                if !groups_to_display.is_empty() {
                    asm.insert("groups_to_display", Value::Array(groups_to_display));
                }
                payload.insert("asm", Value::Array(asm));
            }
        }

        if let Some(tracking) = TrackingHeader::from_headers(headers) {
            let mut filters = PhpArray::new();
            if let Some(opens) = tracking.get_opens() {
                let mut settings = PhpArray::new();
                settings.insert("enable", Value::Int(i64::from(opens)));
                filters.insert("opentrack", filter(settings));
            }
            if let Some(clicks) = tracking.get_clicks() {
                let mut settings = PhpArray::new();
                settings.insert("enable", Value::Int(i64::from(clicks)));
                settings.insert("enable_text", Value::Bool(clicks));
                filters.insert("clicktrack", filter(settings));
            }
            if !filters.is_empty() {
                payload.insert("filters", Value::Array(filters));
            }
        }

        if payload.is_empty() {
            return Ok(());
        }

        // json_encode($payload, \JSON_UNESCAPED_SLASHES): integers and flags always encode
        let encoded = json::encode(&Value::Array(payload), JSON_UNESCAPED_SLASHES, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        headers.add_text_header("X-SMTPAPI", encoded)?;
        headers.remove("X-Sendgrid-SuppressionGroup");
        headers.remove("X-Track");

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

    symfony_mailer::esmtp_subclass!(@inherited);
}

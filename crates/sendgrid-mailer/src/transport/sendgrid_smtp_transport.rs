//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Transport\SendgridSmtpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer Transport/SendgridSmtpTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::JSON_UNESCAPED_SLASHES;
use php2rs_compatibility_tools::value::object::{StdClass, to_array};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::exception::Result;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::esmtp_transport::EsmtpTransport;
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, Headers};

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

/// `json_encode($payload, \JSON_UNESCAPED_SLASHES)`: integers, flags and
/// decoded JSON always encode.
fn encode(payload: &Value) -> String {
    json::encode(payload, JSON_UNESCAPED_SLASHES, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// The properties of `json_decode($header->getBody())` when it is a
/// `\stdClass`.
fn header_payload(header: &Header) -> Option<PhpArray> {
    let Header::Unstructured(header) = header else {
        return None;
    };
    match json::decode_object(header.get_value(), 512, false) {
        Ok(payload @ Value::Object(_)) => Some(to_array(&payload)),
        _ => None,
    }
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
            .with_class(CLASS)
            .with_tracking_headers(Self::add_tracking_headers);
        esmtp.set_username("apikey");
        esmtp.set_password(key);
        Self { esmtp }
    }

    /// `addTrackingHeaders($headers)` (protected; public here for upstream's
    /// `ReflectionMethod` tests): the flags become `filters` of the
    /// `X-SMTPAPI` JSON header. The filters of an explicit header win.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn add_tracking_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
        let Some(tracking) = TrackingHeader::from_headers(headers) else {
            return Ok(());
        };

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

        let payload = match headers.get("X-SMTPAPI") {
            Some(header) => header_payload(header),
            None => Some(PhpArray::new()),
        };
        if !filters.is_empty()
            && let Some(mut payload) = payload
        {
            // the filters of an explicit X-SMTPAPI header win over the generated ones
            let mut merged = payload.get(&Key::from("filters")).map_or_default(to_array);
            for (key, filter) in filters.iter() {
                if merged.get(key).is_none() {
                    merged.insert(key.clone(), filter.clone());
                }
            }
            payload.insert("filters", StdClass::object(merged));
            headers.remove("X-SMTPAPI");
            headers.add_text_header("X-SMTPAPI", encode(&StdClass::object(payload)))?;
        }

        headers.remove(TrackingHeader::NAME);
        Ok(())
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

        if payload.is_empty() {
            return Ok(());
        }

        headers.add_text_header("X-SMTPAPI", encode(&Value::Array(payload)))?;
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

    symfony_mailer::esmtp_subclass!(@inherited);
}

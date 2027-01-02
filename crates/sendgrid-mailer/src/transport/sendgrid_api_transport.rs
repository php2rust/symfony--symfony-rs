//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Transport\SendgridApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer Transport/SendgridApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_body, attachment_content_type, attachment_filename, get,
    html_body, raw_content, status_and_array, string, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::{DateHeader, Header, HeaderBody};
use symfony_mime::{Address, Email};

use crate::header::SuppressionGroupHeader;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Transport\\SendgridApiTransport";

/// `HOST` (`api.%region_dot%sendgrid.com`), without and with a region.
const HOST: &str = "api.sendgrid.com";

/// The headers Sendgrid does not let a message overwrite, see
/// <https://sendgrid.api-docs.io/v3.0/mail-send/mail-send-errors#-Headers-Errors>.
const PROTECTED_HEADERS: [&str; 13] = [
    "x-sg-id",
    "x-sg-eid",
    "received",
    "dkim-signature",
    "content-transfer-encoding",
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "content-type",
    "reply-to",
    "x-track",
];

/// `class SendgridApiTransport extends AbstractApiTransport`.
pub struct SendgridApiTransport {
    api: AbstractApiTransport,
    key: String,
    region: Option<String>,
}

impl fmt::Debug for SendgridApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("SendgridApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl SendgridApiTransport {
    /// `new SendgridApiTransport($key, $client, $dispatcher, $logger,
    /// $region)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        key: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        region: Option<String>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?.with_remote_templates(),
            key: key.into(),
            region,
        })
    }

    /// `setHost($host)`.
    #[must_use]
    pub fn set_host(self, host: Option<&str>) -> Self {
        self.api.http.set_host(host);
        self
    }

    /// `setPort($port)`.
    #[must_use]
    pub fn set_port(self, port: Option<i64>) -> Self {
        self.api.http.set_port(port);
        self
    }

    fn do_send_api(
        &self,
        sent_message: &mut SentMessage,
        email: &Email,
        envelope: &EnvelopeRef,
    ) -> Result<Response> {
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("auth_bearer", Value::from(self.key.as_str()));
        let url = format!("https://{}/v3/mail/send", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Sendgrid server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 202 != status_code {
            return match status_and_array(&response) {
                Ok((_, result)) => {
                    // implode('; ', array_column($result['errors'], 'message'))
                    let messages = match at(&result, "errors") {
                        Value::Array(errors) => errors
                            .iter()
                            .map(|(_, error)| get(error, "message"))
                            .filter(|message| !message.is_null())
                            .map(text)
                            .collect::<Vec<_>>()
                            .join("; "),
                        _ => raw_content(&response)?,
                    };
                    Err(Error::http_transport(
                        format!("Unable to send an email: {messages} (code {status_code})."),
                        response,
                    ))
                }
                Err(ResponseError::Decoding { content, .. }) => Err(Error::http_transport(
                    format!("Unable to send an email: {content} (code {status_code})."),
                    response,
                )),
                Err(ResponseError::Transport(e)) => Err(Error::from_throwable(Box::new(e))),
            };
        }

        let headers = response
            .get_headers(false)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        sent_message.set_message_id(text(get(at(&headers, "x-message-id"), 0)));

        Ok(response)
    }

    /// `$addressStringifier($address)`.
    fn stringify(address: &Address) -> Value {
        let mut stringified = PhpArray::new();
        stringified.insert("email", string(address.get_address()));
        if !address.get_name().is_empty() {
            stringified.insert("name", string(address.get_name()));
        }
        Value::Array(stringified)
    }

    /// `array_map($addressStringifier, $addresses)`.
    fn stringify_all(addresses: &[Address]) -> PhpArray {
        PhpArray::list(addresses.iter().map(Self::stringify))
    }

    /// The `tracking_settings` of a `TrackingHeader`.
    fn tracking_settings(tracking: TrackingHeader) -> PhpArray {
        let mut settings = PhpArray::new();
        if let Some(opens) = tracking.get_opens() {
            let mut open_tracking = PhpArray::new();
            open_tracking.insert("enable", Value::Bool(opens));
            settings.insert("open_tracking", Value::Array(open_tracking));
        }
        if let Some(clicks) = tracking.get_clicks() {
            let mut click_tracking = PhpArray::new();
            click_tracking.insert("enable", Value::Bool(clicks));
            click_tracking.insert("enable_text", Value::Bool(clicks));
            settings.insert("click_tracking", Value::Array(click_tracking));
        }
        settings
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, a header cannot be rendered, the
    /// `Send-At` header is not a date, or there are more than 10 tags
    /// (`TransportException`).
    #[expect(clippy::too_many_lines, reason = "one method, as upstream")]
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let template = email.get_remote_template();
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("personalizations", Value::Array(PhpArray::new()));
        payload.insert("from", Self::stringify(&sender));
        if let Some(template) = template {
            payload.insert("template_id", Value::from(template.get_reference()));
        } else {
            payload.insert("content", Value::Array(Self::get_content(email)));
        }
        if !email.get_attachments().is_empty() {
            payload.insert("attachments", Value::Array(Self::get_attachments(email)?));
        }

        let mut personalization = PhpArray::new();
        personalization.insert(
            "to",
            Value::Array(Self::stringify_all(&AbstractApiTransport::get_recipients(
                email, envelope,
            ))),
        );
        if template.is_none() || email.get_subject().is_some() {
            personalization.insert("subject", email.get_subject().map_or(Value::Null, string));
        }
        if let Some(template) = template
            && !template.get_variables().is_empty()
        {
            personalization.insert(
                "dynamic_template_data",
                Value::Array(template.get_variables().clone()),
            );
        }
        let emails = Self::stringify_all(&email.get_cc());
        if !emails.is_empty() {
            personalization.insert("cc", Value::Array(emails));
        }
        let emails = Self::stringify_all(&email.get_bcc());
        if !emails.is_empty() {
            personalization.insert("bcc", Value::Array(emails));
        }
        if let Some(reply_to) = email.get_reply_to().first() {
            // Email class supports an array of reply-to addresses,
            // but SendGrid only supports a single address
            payload.insert("reply_to", Self::stringify(reply_to));
        }

        let mut custom_arguments = PhpArray::new();
        let mut categories = Vec::new();
        let mut headers = PhpArray::new();

        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            let settings = Self::tracking_settings(tracking);
            if !settings.is_empty() {
                payload.insert("tracking_settings", Value::Array(settings));
            }
        }

        for (name, header) in email.get_headers().all() {
            // these headers can't be overwritten according to Sendgrid docs
            if PROTECTED_HEADERS.contains(&name) {
                continue;
            }

            let value = match header {
                Header::Unstructured(h) => h.get_value().to_vec(),
                _ => Vec::new(),
            };
            if "send-at" == name {
                let Header::Date(header) = header else {
                    return Err(Error::transport(format!(
                        "The \"Send-At\" header must be a \"{}\" instance.",
                        DateHeader::CLASS
                    )));
                };
                payload.insert(
                    "send_at",
                    Value::from(header.get_date_time().get_timestamp()),
                );
            } else if TagHeader::is(header) {
                if 10 == categories.len() {
                    return Err(Error::transport(format!(
                        "Too many \"{}\" instances present in the email headers. Sendgrid does not accept more than 10 categories on an email.",
                        TagHeader::CLASS
                    )));
                }
                // mb_substr($header->getValue(), 0, 255)
                let category: String = String::from_utf8_lossy(&value).chars().take(255).collect();
                categories.push(Value::from(category));
            } else if let Some(key) = MetadataHeader::get_key(header) {
                custom_arguments.insert(key, string(value));
            } else if SuppressionGroupHeader::is(header) {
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
            } else {
                if headers.is_empty() {
                    // $payload['headers'] takes its place where the first one is set
                    payload.insert("headers", Value::Null);
                }
                headers.insert(header.get_name(), string(header.get_body_as_string()?));
            }
        }
        if !headers.is_empty() {
            payload.insert("headers", Value::Array(headers));
        }

        if !categories.is_empty() {
            payload.insert("categories", Value::Array(PhpArray::list(categories)));
        }
        if !custom_arguments.is_empty() {
            personalization.insert("custom_args", Value::Array(custom_arguments));
        }
        payload.insert(
            "personalizations",
            Value::Array(PhpArray::list([Value::Array(personalization)])),
        );

        Ok(payload)
    }

    /// `getContent($email)`.
    fn get_content(email: &Email) -> PhpArray {
        let mut content = Vec::new();
        for (r#type, body) in [
            ("text/plain", text_body(email)),
            ("text/html", html_body(email)),
        ] {
            if let Some(body) = body {
                let mut part = PhpArray::new();
                part.insert("type", Value::from(r#type));
                part.insert("value", string(body));
                content.push(Value::Array(part));
            }
        }
        PhpArray::list(content)
    }

    /// `getAttachments($email)`.
    fn get_attachments(email: &Email) -> Result<PhpArray> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let filename = attachment_filename(&attachment)?;
            let disposition = match headers.get_header_body("Content-Disposition") {
                Some(HeaderBody::Text(disposition)) => Some(disposition),
                _ => None,
            };

            let mut att = PhpArray::new();
            att.insert("content", string(attachment_body(&attachment)?));
            att.insert("type", Value::from(attachment_content_type(&attachment)));
            att.insert("filename", filename.clone().map_or(Value::Null, string));
            att.insert(
                "disposition",
                disposition.clone().map_or(Value::Null, string),
            );

            if disposition.as_deref() == Some(b"inline".as_slice()) {
                let content_id = if attachment.has_content_id() {
                    Value::from(attachment.get_content_id()?)
                } else {
                    filename.map_or(Value::Null, string)
                };
                att.insert("content_id", content_id);
            }

            attachments.push(Value::Array(att));
        }

        Ok(PhpArray::list(attachments))
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        let configured = self.api.http.host().filter(|h| !h.is_empty());
        let host = match (&configured, self.region.as_deref()) {
            (Some(host), _) => host.clone(),
            (None, Some(region)) if region != "global" => format!("api.{region}.sendgrid.com"),
            (None, _) => HOST.to_owned(),
        };
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for SendgridApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.region == other.region
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for SendgridApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sendgrid+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for SendgridApiTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.api.send(
            &self.to_string(),
            CLASS,
            message,
            envelope,
            |sent_message, email, envelope| self.do_send_api(sent_message, &email, &envelope),
        )
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.api.http.base)
    }
}

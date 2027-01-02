//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Transport\MailerSendApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer-send-mailer Transport/MailerSendApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64, json};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::header::{TagHeader, TrackingHeader};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    at, attachment_filename, get, html_body, inline_content_id, string, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody, Headers};
use symfony_mime::{Address, Email};

/// `getEndpoint()`'s default host.
const HOST: &str = "api.mailersend.com";

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Transport\\MailerSendApiTransport";

/// The values of the tag headers, at most 5.
pub(super) fn tags(headers: &Headers) -> Result<Vec<Vec<u8>>> {
    let mut tags = Vec::new();
    for (_, header) in headers.all() {
        if let Header::Unstructured(value) = header
            && TagHeader::is(header)
        {
            if 5 == tags.len() {
                return Err(Error::transport(format!(
                    "Too many \"{}\" instances present in the email headers. MailerSend does not accept more than 5 tags on an email.",
                    TagHeader::CLASS
                )));
            }

            tags.push(value.get_value().to_vec());
        }
    }

    Ok(tags)
}

/// `final class MailerSendApiTransport extends AbstractApiTransport`.
pub struct MailerSendApiTransport {
    api: AbstractApiTransport,
    key: String,
}

impl fmt::Debug for MailerSendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("MailerSendApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl MailerSendApiTransport {
    /// `new MailerSendApiTransport($key, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        key: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?.with_remote_templates(),
            key: key.into(),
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
        let mut headers = PhpArray::new();
        headers.insert("Authorization", Value::from(format!("Bearer {}", self.key)));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}/v1/email", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let read = response.get_status_code().and_then(|status_code| {
            let content = response.get_content(false)?;
            let headers = response.get_headers(false)?;
            Ok((status_code, content, headers))
        });
        let (status_code, content, response_headers) = match read {
            Ok(read) => read,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the remote MailerSend server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        let result = if content.as_bytes().is_empty() {
            PhpArray::new()
        } else {
            match json::decode_assoc(content.as_bytes(), 512, true) {
                Ok(Value::Array(result)) => result,
                decoded => {
                    let message = decoded.map_or_else(
                        |error| error.message().to_owned(),
                        |_| "Expected a JSON object.".to_owned(),
                    );
                    return Err(Error::http_transport(
                        format!(
                            "Unable to send an email: \"{}\" (code {status_code}).",
                            content.to_string_lossy()
                        ),
                        response,
                    )
                    .with_previous(Arc::new(Error::new(
                        Class::Other(
                            ["JsonException", "Exception", "Throwable"]
                                .map(str::to_owned)
                                .to_vec(),
                        ),
                        message,
                    ))));
                }
            }
        };

        if 202 != status_code {
            let message = match at(&result, "message") {
                Value::Null => content.to_string_lossy().into_owned(),
                message => text(message),
            };
            return Err(Error::http_transport(
                format!("Unable to send an email: {message} (code {status_code})."),
                response,
            ));
        }

        let warning_type = get(get(at(&result, "warnings"), 0), "type");
        if matches!(warning_type, Value::String(t) if t.as_bytes() == b"ALL_SUPPRESSED") {
            let message = match at(&result, "message") {
                Value::Null => "All suppressed".to_owned(),
                message => text(message),
            };
            return Err(Error::http_transport(
                format!("Unable to send an email: {message}"),
                response,
            ));
        }

        let message_id = get(at(&response_headers, "x-message-id"), 0);
        if !message_id.is_null() {
            sent_message.set_message_id(text(message_id));
        }

        Ok(response)
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, the email has more than 5 tags, or
    /// an attachment cannot be rendered.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let template = email.get_remote_template();
        let recipients = AbstractApiTransport::get_recipients(email, envelope);

        let mut from = PhpArray::new();
        // array_filter(): an empty name is left out.
        if !sender.get_address().is_empty() {
            from.insert("email", string(sender.get_address()));
        }
        if !sender.get_name().is_empty() {
            from.insert("name", string(sender.get_name()));
        }

        let mut payload = PhpArray::new();
        payload.insert("from", Value::Array(from));
        payload.insert("to", Self::prepare_addresses(&recipients));
        if template.is_none() || email.get_subject().is_some() {
            payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        }
        if let Some(template) = template {
            payload.insert("template_id", Value::from(template.get_reference()));
            let variables = template.get_variables();
            if !variables.is_empty() {
                payload.insert(
                    "personalization",
                    Value::Array(PhpArray::list(recipients.iter().map(|recipient| {
                        let mut personalization = PhpArray::new();
                        personalization.insert("email", string(recipient.get_address()));
                        personalization.insert("data", Value::Array(variables.clone()));
                        Value::Array(personalization)
                    }))),
                );
            }
        }

        let attachments = Self::prepare_attachments(email)?;
        if !attachments.is_empty() {
            payload.insert("attachments", Value::Array(attachments));
        }

        let reply_to = email.get_reply_to();
        if !reply_to.is_empty() {
            payload.insert("reply_to", Self::prepare_address(&reply_to[0]));
        }

        let cc = email.get_cc();
        if !cc.is_empty() {
            payload.insert("cc", Self::prepare_addresses(&cc));
        }

        let bcc = email.get_bcc();
        if !bcc.is_empty() {
            payload.insert("bcc", Self::prepare_addresses(&bcc));
        }

        if let Some(text) = text_body(email) {
            payload.insert("text", string(text));
        }

        if let Some(html) = html_body(email) {
            payload.insert("html", string(html));
        }

        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            let mut settings = PhpArray::new();
            for (field, flag) in [
                ("track_opens", tracking.get_opens()),
                ("track_clicks", tracking.get_clicks()),
            ] {
                if let Some(flag) = flag {
                    settings.insert(field, Value::Bool(flag));
                }
            }
            if !settings.is_empty() {
                payload.insert("settings", Value::Array(settings));
            }
        }

        let tags = tags(email.get_headers())?;
        if !tags.is_empty() {
            payload.insert(
                "tags",
                Value::Array(PhpArray::list(tags.into_iter().map(string))),
            );
        }

        Ok(payload)
    }

    /// One entry of `prepareAddresses()`.
    fn prepare_address(address: &Address) -> Value {
        let mut recipient = PhpArray::new();
        recipient.insert("email", string(address.get_address()));
        recipient.insert("name", string(address.get_name()));
        Value::Array(recipient)
    }

    /// `prepareAddresses($addresses)`.
    fn prepare_addresses(addresses: &[Address]) -> Value {
        Value::Array(PhpArray::list(addresses.iter().map(Self::prepare_address)))
    }

    /// `prepareAttachments($email)`.
    fn prepare_attachments(email: &Email) -> Result<PhpArray> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let filename = attachment_filename(&attachment)?;

            let mut att = PhpArray::new();
            att.insert("content", string(base64::encode(&attachment.get_body()?)));
            att.insert("filename", filename.map_or(Value::Null, string));

            if let Some(HeaderBody::Text(disposition)) =
                headers.get_header_body("Content-Disposition")
                && disposition == b"inline"
            {
                att.insert("disposition", Value::from("inline"));
                att.insert("id", string(inline_content_id(&attachment)?));
            }

            attachments.push(Value::Array(att));
        }

        Ok(PhpArray::list(attachments))
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        let host = self
            .api
            .http
            .host()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| HOST.to_owned());
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for MailerSendApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MailerSendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mailersend+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for MailerSendApiTransport {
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

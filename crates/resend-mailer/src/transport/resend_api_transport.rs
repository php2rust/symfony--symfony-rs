//! Port of Symfony\Component\Mailer\Bridge\Resend\Transport\ResendApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/resend-mailer Transport/ResendApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_body, attachment_filename, html_body, inline_content_id,
    is_inline, status_and_array, string, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::{Header, Headers};
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Resend\\Transport\\ResendApiTransport";

/// `final class ResendApiTransport extends AbstractApiTransport`.
pub struct ResendApiTransport {
    api: AbstractApiTransport,
    api_key: String,
}

impl fmt::Debug for ResendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $apiKey
        f.debug_struct("ResendApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl ResendApiTransport {
    /// `new ResendApiTransport($apiKey, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        api_key: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?.with_remote_templates(),
            api_key: api_key.into(),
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
        headers.insert(
            "Authorization",
            Value::from(format!("Bearer {}", self.api_key)),
        );
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}/emails", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let (status_code, result) = match status_and_array(&response) {
            Ok(decoded) => decoded,
            Err(ResponseError::Decoding {
                status_code,
                content,
            }) => {
                return Err(Error::http_transport(
                    format!("Unable to send an email: {content} (code {status_code})."),
                    response,
                ));
            }
            Err(ResponseError::Transport(e)) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Resend server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let content = response
                .get_content(false)
                .map_err(|e| Error::from_throwable(Box::new(e)))?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send an email: {} (code {status_code}).",
                    String::from_utf8_lossy(&content)
                ),
                response,
            ));
        }

        sent_message.set_message_id(text(at(&result, "id")));

        Ok(response)
    }

    /// `formatAddresses($addresses)`.
    fn format_addresses(addresses: &[Address]) -> Result<Value> {
        let mut formatted_addresses = Vec::new();
        for address in addresses {
            formatted_addresses.push(string(address.to_string()?));
        }

        if formatted_addresses.len() > 50 {
            return Err(Error::invalid_argument(
                "Resend API does not support more than 50 recipients.",
            ));
        }

        Ok(Value::Array(PhpArray::list(formatted_addresses)))
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, a header cannot be rendered, or
    /// there are more than 50 addresses in a field.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let template = email.get_remote_template();
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("from", string(sender.to_string()?));
        payload.insert(
            "to",
            Self::format_addresses(&AbstractApiTransport::get_recipients(email, envelope))?,
        );
        if template.is_none() || email.get_subject().is_some() {
            payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        }
        if let Some(template) = template {
            let mut content = PhpArray::new();
            content.insert("id", Value::from(template.get_reference()));
            if !template.get_variables().is_empty() {
                content.insert("variables", Value::Array(template.get_variables().clone()));
            }
            payload.insert("template", Value::Array(content));
        }
        let attachments = Self::prepare_attachments(email)?;
        if !attachments.is_empty() {
            payload.insert("attachments", Value::Array(attachments));
        }
        let emails = email.get_reply_to();
        if !emails.is_empty() {
            payload.insert("reply_to", Self::format_addresses(&emails)?);
        }
        let emails = email.get_cc();
        if !emails.is_empty() {
            payload.insert("cc", Self::format_addresses(&emails)?);
        }
        let emails = email.get_bcc();
        if !emails.is_empty() {
            payload.insert("bcc", Self::format_addresses(&emails)?);
        }
        if let Some(text) = text_body(email) {
            payload.insert("text", string(text));
        }
        if let Some(html) = html_body(email) {
            payload.insert("html", string(html));
        }
        // array_merge($payload, $headersAndTags)
        for (key, value) in Self::prepare_headers_and_tags(email.get_headers())? {
            payload.insert(key, value);
        }

        Ok(payload)
    }

    /// `prepareAttachments($email)`.
    fn prepare_attachments(email: &Email) -> Result<PhpArray> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let filename = attachment_filename(&attachment)?;
            let mut att = PhpArray::new();
            att.insert("filename", filename.clone().map_or(Value::Null, string));
            att.insert("content", string(attachment_body(&attachment)?));

            if is_inline(&attachment)? {
                // Resend requires content ids to be shorter than 128 characters
                let content_id = if filename.is_some_and(|filename| filename.len() >= 128) {
                    attachment.get_content_id()?.into_bytes()
                } else {
                    inline_content_id(&attachment)?
                };
                att.insert("content_id", string(content_id));
            }
            attachments.push(Value::Array(att));
        }

        Ok(PhpArray::list(attachments))
    }

    /// `prepareHeadersAndTags($headers)`.
    fn prepare_headers_and_tags(headers: &Headers) -> Result<Vec<(&'static str, Value)>> {
        let mut tags = Vec::new();
        let mut custom = PhpArray::new();
        for (name, header) in headers.all() {
            if [
                "from",
                "sender",
                "return-path",
                "to",
                "cc",
                "bcc",
                "subject",
                "reply-to",
            ]
            .contains(&name)
            {
                continue;
            }

            if MetadataHeader::is(header) {
                let mut tag = PhpArray::new();
                tag.insert(
                    "name",
                    Value::from(MetadataHeader::get_key(header).unwrap_or_default()),
                );
                if let Header::Unstructured(header) = header {
                    tag.insert("value", string(header.get_value()));
                }
                tags.push(Value::Array(tag));

                continue;
            }

            let mut body = header.get_body_as_string()?;
            body.retain(|&b| b != b'\r' && b != b'\n');
            custom.insert(header.get_name(), string(body));
        }

        let mut headers_and_tags = Vec::new();
        if !tags.is_empty() {
            headers_and_tags.push(("tags", Value::Array(PhpArray::list(tags))));
        }
        if !custom.is_empty() {
            headers_and_tags.push(("headers", Value::Array(custom)));
        }
        Ok(headers_and_tags)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        let host = self
            .api
            .http
            .host()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| "api.resend.com".to_owned());
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for ResendApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.api_key == other.api_key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for ResendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "resend+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for ResendApiTransport {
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

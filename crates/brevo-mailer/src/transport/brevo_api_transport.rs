//! Port of Symfony\Component\Mailer\Bridge\Brevo\Transport\BrevoApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-mailer Transport/BrevoApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_body, attachment_filename, combined_tracking, html_body,
    status_and_array, string, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{
    EnvelopeRef, RemoteTemplateEmail, RemoteTemplateEmailExt as _, SentMessage, SharedMessage,
};
use symfony_mime::header::{Header, Headers};
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Transport\\BrevoApiTransport";

/// `final class BrevoApiTransport extends AbstractApiTransport implements
/// RemoteTemplateTransportInterface`.
pub struct BrevoApiTransport {
    api: AbstractApiTransport,
    key: String,
}

impl fmt::Debug for BrevoApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("BrevoApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl BrevoApiTransport {
    /// `new BrevoApiTransport($key, $client, $dispatcher, $logger)`.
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
        headers.insert("api-key", Value::from(self.key.as_str()));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}/v3/smtp/email", self.get_endpoint());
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
                    "Could not reach the remote Brevo server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 201 != status_code {
            let message = match at(&result, "message") {
                Value::Null => {
                    let content = response
                        .get_content(false)
                        .map_err(|e| Error::from_throwable(Box::new(e)))?;
                    String::from_utf8_lossy(&content).into_owned()
                }
                message => text(message),
            };
            return Err(Error::http_transport(
                format!("Unable to send an email: {message} (code {status_code})."),
                response,
            ));
        }

        sent_message.set_message_id(text(at(&result, "messageId")));

        Ok(response)
    }

    /// `formatAddresses($addresses, $tracking)`.
    fn format_addresses(addresses: &[Address], tracking: Option<bool>) -> Result<Vec<Value>> {
        let mut formatted_addresses = Vec::new();
        for address in addresses {
            formatted_addresses.push(Self::format_address(address, tracking)?);
        }

        Ok(formatted_addresses)
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender or a header cannot be rendered.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        // Brevo has a single combined "tracking consent" flag, which
        // anonymises the open and click events rather than disabling them.
        let tracking = combined_tracking(email.get_headers());
        let template = email.get_remote_template();
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("sender", Self::format_address(&sender, None)?);
        payload.insert(
            "to",
            Value::Array(PhpArray::list(Self::format_addresses(
                &AbstractApiTransport::get_recipients(email, envelope),
                tracking,
            )?)),
        );
        let subject = email.get_subject();
        if template.is_none() || subject.is_some() {
            payload.insert("subject", subject.map_or(Value::Null, string));
        }
        if let Some(template) = template {
            let reference = template.get_reference();
            // ctype_digit()
            if reference.is_empty() || !reference.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Error::invalid_argument(format!(
                    "The Brevo API expects a numeric template id, \"{reference}\" given."
                )));
            }
            payload.insert(
                "templateId",
                Value::Int(ops::to_int(&Value::from(reference))),
            );
            if !template.get_variables().is_empty() {
                payload.insert("params", Value::Array(template.get_variables().clone()));
            }
        }
        let attachments = Self::prepare_attachments(email)?;
        if !attachments.is_empty() {
            payload.insert("attachment", Value::Array(attachments));
        }
        let emails = email.get_reply_to();
        if !emails.is_empty() {
            // current($this->formatAddresses($emails))
            if let Some(first) = Self::format_addresses(&emails, None)?.into_iter().next() {
                payload.insert("replyTo", first);
            }
        }
        let emails = email.get_cc();
        if !emails.is_empty() {
            payload.insert(
                "cc",
                Value::Array(PhpArray::list(Self::format_addresses(&emails, tracking)?)),
            );
        }
        let emails = email.get_bcc();
        if !emails.is_empty() {
            payload.insert(
                "bcc",
                Value::Array(PhpArray::list(Self::format_addresses(&emails, tracking)?)),
            );
        }
        if let Some(text) = text_body(email) {
            payload.insert("textContent", string(text));
        }
        if let Some(html) = html_body(email) {
            payload.insert("htmlContent", string(html));
        }
        // array_merge($payload, $headersAndTags)
        for (key, value) in Self::prepare_headers_and_tags(email.get_headers())?.iter() {
            payload.insert(key.clone(), value.clone());
        }

        Ok(payload)
    }

    /// `prepareAttachments($email)`.
    fn prepare_attachments(email: &Email) -> Result<PhpArray> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let mut att = PhpArray::new();
            att.insert("content", string(attachment_body(&attachment)?));
            att.insert(
                "name",
                attachment_filename(&attachment)?.map_or(Value::Null, string),
            );
            attachments.push(Value::Array(att));
        }

        Ok(PhpArray::list(attachments))
    }

    /// `prepareHeadersAndTags($headers)`.
    fn prepare_headers_and_tags(headers: &Headers) -> Result<PhpArray> {
        let mut headers_and_tags = PhpArray::new();
        for (name, header) in headers.all() {
            if [
                "from",
                "sender",
                "to",
                "cc",
                "bcc",
                "subject",
                "reply-to",
                "content-type",
                "accept",
                "api-key",
            ]
            .contains(&name)
            {
                continue;
            }
            let value = || match header {
                Header::Unstructured(header) => string(header.get_value()),
                _ => Value::Null,
            };
            if TagHeader::is(header) {
                append(&mut headers_and_tags, "tags", None, value());

                continue;
            }
            if let Some(key) = MetadataHeader::get_key(header) {
                let mut key = key.to_lowercase();
                if let Some(first) = key.get(..1) {
                    key = format!("{}{}", first.to_uppercase(), &key[1..]);
                }
                append(
                    &mut headers_and_tags,
                    "headers",
                    Some(&format!("X-Mailin-{key}")),
                    value(),
                );

                continue;
            }
            if "templateid" == name {
                deprecated_header(name, "select a Brevo template");
                headers_and_tags.insert(header.get_name(), Value::Int(ops::to_int(&value())));

                continue;
            }
            if "params" == name {
                deprecated_header(name, "define the variables of a Brevo template");
                if let Header::Parameterized(header) = header {
                    let mut parameters = PhpArray::new();
                    for (key, value) in header.get_parameters() {
                        parameters.insert(key.as_str(), value.clone().map_or(Value::Null, string));
                    }
                    headers_and_tags.insert(header.get_name(), Value::Array(parameters));
                }

                continue;
            }
            if header.get_name().eq_ignore_ascii_case(TrackingHeader::NAME) {
                continue;
            }
            append(
                &mut headers_and_tags,
                "headers",
                Some(header.get_name()),
                string(header.get_body_as_string()?),
            );
        }

        Ok(headers_and_tags)
    }

    /// `formatAddress($address, $tracking)`.
    fn format_address(address: &Address, tracking: Option<bool>) -> Result<Value> {
        let mut formatted_address = PhpArray::new();
        formatted_address.insert("email", string(address.get_encoded_address()?));

        if !address.get_name().is_empty() && address.get_name() != b"0" {
            formatted_address.insert("name", string(address.get_name()));
        }

        if let Some(tracking) = tracking {
            formatted_address.insert("contactPixelTrackingConsent", Value::Bool(tracking));
        }

        Ok(Value::Array(formatted_address))
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        let host = self
            .api
            .http
            .host()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| "api.brevo.com".to_owned());
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// The deprecation of an email header that a `RemoteTemplateEmail` replaces.
fn deprecated_header(name: &str, usage: &str) {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/brevo-mailer",
        b"8.2",
        format!(
            "Using the \"{name}\" email header to {usage} is deprecated, use a \"{}\" instead.",
            RemoteTemplateEmail::CLASS
        )
        .as_bytes(),
    );
}

/// `$array[$key][] = $value` (`name` `None`) or `$array[$key][$name] =
/// $value`, creating the inner array.
fn append(array: &mut PhpArray, key: &str, name: Option<&str>, value: Value) {
    let key = Key::from(key);
    if !matches!(array.get(&key), Some(Value::Array(_))) {
        array.insert(key.clone(), Value::Array(PhpArray::new()));
    }
    if let Some(Value::Array(list)) = array.get_mut(&key) {
        match name {
            Some(name) => list.insert(name, value),
            None => {
                let _ = list.push(value);
            }
        }
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for BrevoApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for BrevoApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "brevo+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for BrevoApiTransport {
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

//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Transport\MailtrapApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailtrap-mailer Transport/MailtrapApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_content_type, attachment_filename, body_value, raw_content,
    status_and_array, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody};
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Transport\\MailtrapApiTransport";

/// `LIVE_API_HOST`.
const LIVE_API_HOST: &str = "send.api.mailtrap.io";
/// `SANDBOX_API_HOST`.
const SANDBOX_API_HOST: &str = "sandbox.api.mailtrap.io";
/// `HEADERS_TO_BYPASS`.
const HEADERS_TO_BYPASS: [&str; 7] = [
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "content-type",
    "sender",
];

/// `final class MailtrapApiTransport extends AbstractApiTransport`.
pub struct MailtrapApiTransport {
    api: AbstractApiTransport,
    token: String,
    inbox_id: Option<i64>,
}

impl fmt::Debug for MailtrapApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $token
        f.debug_struct("MailtrapApiTransport")
            .field("endpoint", &self.get_endpoint())
            .field("inbox_id", &self.inbox_id)
            .finish_non_exhaustive()
    }
}

impl MailtrapApiTransport {
    /// `new MailtrapApiTransport($token, $client, $dispatcher, $logger,
    /// $inboxId)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        token: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        inbox_id: Option<i64>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?.with_remote_templates(),
            token: token.into(),
            inbox_id,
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

    fn do_send_api(&self, email: &Email, envelope: &EnvelopeRef) -> Result<Response> {
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("auth_bearer", Value::from(self.token.as_str()));
        let url = format!(
            "https://{}/api/send{}",
            self.get_endpoint(),
            self.inbox_id
                .map_or_else(String::new, |inbox_id| format!("/{inbox_id}"))
        );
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
                    "Could not reach the remote Mailtrap server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            // implode(', ', $result['errors'])
            let errors = match at(&result, "errors") {
                Value::Array(errors) => errors
                    .iter()
                    .map(|(_, error)| text(error))
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => raw_content(&response)?,
            };
            return Err(Error::http_transport(
                format!("Unable to send email: \"{errors}\" (status code {status_code})."),
                response,
            ));
        }

        Ok(response)
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, an address or header cannot be
    /// rendered, or there is more than one tag (`TransportException`).
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let template = email.get_remote_template();
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("from", Self::encode_email(&sender)?);
        payload.insert(
            "to",
            Self::encode_emails(&AbstractApiTransport::get_recipients(email, envelope))?,
        );
        payload.insert("cc", Self::encode_emails(&email.get_cc())?);
        payload.insert("bcc", Self::encode_emails(&email.get_bcc())?);
        if let Some(template) = template {
            if email.get_subject().is_some() {
                return Err(Error::invalid_argument(
                    "Mailtrap does not support overriding the subject of a template; define the subject in the template itself.",
                ));
            }
            payload.insert("template_uuid", Value::from(template.get_reference()));
            if !template.get_variables().is_empty() {
                payload.insert(
                    "template_variables",
                    Value::Array(template.get_variables().clone()),
                );
            }
        } else {
            payload.insert("subject", email.get_subject().map_or(Value::Null, string));
            payload.insert(
                "text",
                email.get_text_body().map_or(Value::Null, body_value),
            );
            payload.insert(
                "html",
                email.get_html_body().map_or(Value::Null, body_value),
            );
        }
        payload.insert("attachments", Value::Array(Self::get_attachments(email)?));

        let mut custom_variables = PhpArray::new();
        let mut headers = PhpArray::new();
        for (name, header) in email.get_headers().all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            let value = match header {
                Header::Unstructured(h) => string(h.get_value()),
                _ => Value::Null,
            };

            if TagHeader::is(header) {
                if template.is_some() {
                    return Err(Error::invalid_argument(
                        "Mailtrap does not allow a category when using a template; define the category in the template itself.",
                    ));
                }
                if payload.contains_key(&Key::from("category")) {
                    return Err(Error::transport(
                        "Mailtrap only allows a single category per email.",
                    ));
                }
                payload.insert("category", value);
                continue;
            }

            if let Some(key) = MetadataHeader::get_key(header) {
                if custom_variables.is_empty() {
                    // $payload['custom_variables'] takes its place where the first one is set
                    payload.insert("custom_variables", Value::Null);
                }
                custom_variables.insert(key, value);
                continue;
            }

            if headers.is_empty() {
                // $payload['headers'] takes its place where the first one is set
                payload.insert("headers", Value::Null);
            }
            headers.insert(header.get_name(), string(header.get_body_as_string()?));
        }
        if !custom_variables.is_empty() {
            payload.insert("custom_variables", Value::Array(custom_variables));
        }
        if !headers.is_empty() {
            payload.insert("headers", Value::Array(headers));
        }

        Ok(payload)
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
            att.insert("content", string(attachment.body_to_string()?));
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

    /// `array_map(self::encodeEmail(...), $addresses)`.
    fn encode_emails(addresses: &[Address]) -> Result<Value> {
        let mut encoded = Vec::with_capacity(addresses.len());
        for address in addresses {
            encoded.push(Self::encode_email(address)?);
        }
        Ok(Value::Array(PhpArray::list(encoded)))
    }

    /// `encodeEmail($address)`: `array_filter()` drops an empty name.
    fn encode_email(address: &Address) -> Result<Value> {
        let mut encoded = PhpArray::new();
        let email = address.get_encoded_address()?;
        if !email.is_empty() {
            encoded.insert("email", string(email));
        }
        if !address.get_name().is_empty() {
            encoded.insert("name", string(address.get_name()));
        }
        Ok(Value::Array(encoded))
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        let host = match self.api.http.host().filter(|h| !h.is_empty()) {
            Some(host) => host,
            None if self.inbox_id.is_some() => SANDBOX_API_HOST.to_owned(),
            None => LIVE_API_HOST.to_owned(),
        };
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for MailtrapApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.token == other.token
            && self.inbox_id == other.inbox_id
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MailtrapApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.inbox_id {
            Some(inbox_id) => write!(
                f,
                "mailtrap+sandbox://{}/?inboxId={inbox_id}",
                self.get_endpoint()
            ),
            None => write!(f, "mailtrap+api://{}", self.get_endpoint()),
        }
    }
}

impl TransportInterface for MailtrapApiTransport {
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
            |_, email, envelope| self.do_send_api(&email, &envelope),
        )
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.api.http.base)
    }
}

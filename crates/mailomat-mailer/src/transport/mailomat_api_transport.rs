//! Port of Symfony\Component\Mailer\Bridge\Mailomat\Transport\MailomatApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailomat-mailer Transport/MailomatApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_content_type, attachment_filename, get, raw_content,
    status_and_array, string, text, truthy,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::HeaderBody;
use symfony_mime::{Address, Email};

/// `MailomatApiTransport::HOST`.
const HOST: &str = "api.mailomat.swiss";

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Transport\\MailomatApiTransport";

/// `final class MailomatApiTransport extends AbstractApiTransport`.
pub struct MailomatApiTransport {
    api: AbstractApiTransport,
    key: String,
}

impl fmt::Debug for MailomatApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("MailomatApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl MailomatApiTransport {
    /// `new MailomatApiTransport($key, $client, $dispatcher, $logger)`.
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
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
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
        headers.insert("Accept", Value::from("application/json"));
        let mut options = PhpArray::new();
        options.insert("auth_bearer", Value::from(self.key.as_str()));
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}/message", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let (status_code, result) = match status_and_array(&response) {
            Ok(decoded) => decoded,
            Err(ResponseError::Transport(e)) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Mailomat server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
            Err(ResponseError::Decoding {
                status_code,
                content,
            }) => {
                return Err(Error::http_transport(
                    format!("Unable to send an email: {content} (code {status_code})."),
                    response,
                ));
            }
        };

        if 202 != status_code {
            let Value::Array(violations) = at(&result, "violations") else {
                let content = raw_content(&response)?;
                return Err(Error::http_transport(
                    format!("Unable to send an email: {content} (code {status_code})."),
                    response,
                ));
            };
            let violations: Vec<String> = violations
                .values()
                .map(|violation| {
                    let property_path = text(get(violation, "propertyPath"));
                    let message = text(get(violation, "message"));
                    if truthy(property_path.as_bytes()) {
                        format!("({property_path}) {message}")
                    } else {
                        message
                    }
                })
                .collect();

            return Err(Error::http_transport(
                format!(
                    "Unable to send an email: {} (code {status_code}).",
                    violations.join("; ")
                ),
                response,
            ));
        }

        let message_uuid = at(&result, "messageUuid");
        if !message_uuid.is_null() {
            sent_message.set_message_id(text(message_uuid));
        }

        Ok(response)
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

    /// `array_map([$this, 'addressToPayload'], $addresses)`.
    fn addresses_to_payload(addresses: &[Address]) -> Value {
        Value::Array(PhpArray::list(
            addresses.iter().map(Self::address_to_payload),
        ))
    }

    /// `getPayload($email, $envelope)` (private; public here for tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender or an attachment cannot be read.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("from", Self::address_to_payload(&sender));
        payload.insert(
            "to",
            Self::addresses_to_payload(&AbstractApiTransport::get_recipients(email, envelope)),
        );
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        payload.insert(
            "text",
            email
                .get_text_body()
                .and_then(AbstractApiTransport::body_string)
                .map_or(Value::Null, string),
        );
        payload.insert(
            "html",
            email
                .get_html_body()
                .and_then(AbstractApiTransport::body_string)
                .map_or(Value::Null, string),
        );
        payload.insert("attachments", Value::Array(Self::get_attachments(email)?));

        if !email.get_cc().is_empty() {
            payload.insert("cc", Self::addresses_to_payload(&email.get_cc()));
        }

        if !email.get_bcc().is_empty() {
            payload.insert("bcc", Self::addresses_to_payload(&email.get_bcc()));
        }

        if !email.get_reply_to().is_empty() {
            payload.insert("replyTo", Self::addresses_to_payload(&email.get_reply_to()));
        }

        Ok(payload)
    }

    /// `addressToPayload($address)`.
    fn address_to_payload(address: &Address) -> Value {
        let mut payload = PhpArray::new();
        payload.insert("email", string(address.get_address()));

        if !address.get_name().is_empty() {
            payload.insert("name", string(address.get_name()));
        }

        Value::Array(payload)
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
            att.insert("filename", filename.clone().map_or(Value::Null, string));
            att.insert("contentBase64", string(attachment.body_to_string()?));
            att.insert(
                "contentType",
                Value::from(attachment_content_type(&attachment)),
            );

            if disposition.as_deref() == Some(b"inline".as_slice()) {
                let mut cid = b"cid:".to_vec();
                if attachment.has_content_id() {
                    cid.extend_from_slice(attachment.get_content_id()?.as_bytes());
                } else {
                    cid.extend_from_slice(filename.as_deref().unwrap_or_default());
                }
                att.insert("ContentID", string(cid));
            }

            attachments.push(Value::Array(att));
        }

        Ok(PhpArray::list(attachments))
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for MailomatApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MailomatApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mailomat+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for MailomatApiTransport {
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

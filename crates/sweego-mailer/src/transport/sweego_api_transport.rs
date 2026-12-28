//! Port of Symfony\Component\Mailer\Bridge\Sweego\Transport\SweegoApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-mailer Transport/SweegoApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_filename, html_body, status_and_array, string, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{HeaderBody, Headers};
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Transport\\SweegoApiTransport";

/// `final class SweegoApiTransport extends AbstractApiTransport`.
pub struct SweegoApiTransport {
    api: AbstractApiTransport,
    api_key: String,
}

impl fmt::Debug for SweegoApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $apiKey
        f.debug_struct("SweegoApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl SweegoApiTransport {
    /// `new SweegoApiTransport($apiKey, $client, $dispatcher, $logger)`.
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
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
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
        headers.insert("Api-Key", Value::from(self.api_key.as_str()));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}/send", self.get_endpoint());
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
                    "Could not reach the remote Sweego server.",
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

        sent_message.set_message_id(text(at(&result, "transaction_id")));

        Ok(response)
    }

    /// `formatAddresses($addresses)`.
    fn format_addresses(addresses: &[Address]) -> Result<Value> {
        let mut list = Vec::new();
        for address in addresses {
            list.push(Self::format_address(address)?);
        }
        Ok(Value::Array(PhpArray::list(list)))
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, a header cannot be rendered, or the
    /// email has more than 5 headers to send.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        // "From" and "Subject" headers are handled by the message itself
        let mut payload = PhpArray::new();
        payload.insert(
            "recipients",
            Self::format_addresses(&AbstractApiTransport::get_recipients(email, envelope))?,
        );
        payload.insert("from", Self::format_address(&sender)?);
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        payload.insert("campaign-type", Value::from("transac"));
        payload.insert("channel", Value::from("email"));

        let emails = email.get_cc();
        if !emails.is_empty() {
            payload.insert("cc", Self::format_addresses(&emails)?);
        }

        let emails = email.get_bcc();
        if !emails.is_empty() {
            payload.insert("bcc", Self::format_addresses(&emails)?);
        }

        // Sweego API supports a single reply-to address
        if let Some(reply_to) = email.get_reply_to().first() {
            payload.insert("reply-to", Self::format_address(reply_to)?);
        }

        if let Some(text) = text_body(email) {
            payload.insert("message-txt", string(text));
        }

        if let Some(html) = html_body(email) {
            payload.insert("message-html", string(html));
        }

        if !email.get_attachments().is_empty() {
            payload.insert("attachments", Value::Array(Self::get_attachments(email)?));
        }

        let headers = Self::prepare_headers(email.get_headers())?;
        if headers.len() > 5 {
            return Err(Error::invalid_argument(
                "Sweego API supports up to 5 headers.",
            ));
        }
        payload.insert("headers", Value::Array(headers));

        payload.insert("provider", Value::from("sweego"));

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

    /// `prepareHeaders($headers)`.
    fn prepare_headers(headers: &Headers) -> Result<PhpArray> {
        let mut headers_prepared = PhpArray::new();
        for (name, header) in headers.all() {
            // Sweego API does not accept those headers, and a Bcc header would show the Bcc addresses to every recipient.
            if ["to", "cc", "bcc", "from", "subject", "reply-to"].contains(&name) {
                continue;
            }

            headers_prepared.insert(header.get_name(), string(header.get_body_as_string()?));
        }

        Ok(headers_prepared)
    }

    /// `formatAddress($address)`.
    fn format_address(address: &Address) -> Result<Value> {
        let mut formatted_address = PhpArray::new();
        formatted_address.insert("email", string(address.get_encoded_address()?));

        if !address.get_name().is_empty() && address.get_name() != b"0" {
            formatted_address.insert("name", string(address.get_name()));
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
            .unwrap_or_else(|| "api.sweego.io".to_owned());
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for SweegoApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.api_key == other.api_key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for SweegoApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sweego+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for SweegoApiTransport {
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

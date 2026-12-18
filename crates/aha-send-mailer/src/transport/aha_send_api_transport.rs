//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Transport\AhaSendApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aha-send-mailer Transport/AhaSendApiTransport.php

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, Value, base64};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::TagHeader;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_content_type, html_body, status_and_array, string, text,
    text_body, truthy,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody, Headers};
use symfony_mime::{Address, Email};

use crate::event::AhaSendDeliveryEvent;

/// `AhaSendApiTransport::HOST`.
const HOST: &str = "api.ahasend.com";

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Transport\\AhaSendApiTransport";

/// The headers `prepareHeaders()` leaves out: the API does not accept
/// them, and a `Bcc` header would show the Bcc addresses to every
/// recipient.
const HEADERS_TO_BYPASS: [&str; 5] = ["to", "from", "subject", "reply-to", "bcc"];

/// `final class AhaSendApiTransport extends AbstractApiTransport`.
pub struct AhaSendApiTransport {
    api: AbstractApiTransport,
    api_key: String,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

impl fmt::Debug for AhaSendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $apiKey
        f.debug_struct("AhaSendApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl AhaSendApiTransport {
    /// `new AhaSendApiTransport($apiKey, $client, $dispatcher, $logger)`.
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
            api: AbstractApiTransport::new(client, dispatcher.clone(), logger)?,
            api_key: api_key.into(),
            dispatcher,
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
        let mut headers = PhpArray::new();
        headers.insert("X-Api-Key", Value::from(self.api_key.as_str()));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}/v1/email/send", self.get_endpoint());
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
                    "Could not reach the remote AhaSend server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 201 != status_code {
            let content = response.get_content(false).map_or_else(
                |_| String::new(),
                |content| content.to_string_lossy().into_owned(),
            );
            return Err(Error::http_transport(
                format!("Unable to send an email: {content} (code {status_code})."),
                response,
            ));
        }

        if php_value::ops::to_int(at(&result, "fail_count")) > 0
            && let Some(dispatcher) = &self.dispatcher
            && let Value::Array(errors) = at(&result, "errors")
        {
            for error in errors.values() {
                let mut event = AhaSendDeliveryEvent::new(text(error));
                dispatcher
                    .dispatch(&mut event, None)
                    .map_err(Error::from_throwable)?;
            }
        }

        Ok(response)
    }

    /// `formatAddresses($addresses)`.
    fn format_addresses(addresses: &[Address]) -> Result<Value> {
        let mut list = Vec::new();
        for address in addresses {
            list.push(Value::Array(Self::format_address(address)?));
        }
        Ok(Value::Array(PhpArray::list(list)))
    }

    /// `getPayload($email, $envelope)` (private; public here for
    /// upstream's `ReflectionMethod` tests). `"From"` and `"Subject"`
    /// headers are handled by the message itself.
    ///
    /// Upstream's `prepareHeaders()` also adds the `AhaSend-Tags` header
    /// to the email; the email is read-only here, and the payload holds
    /// the header.
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, or an address, header or
    /// attachment cannot be rendered.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let (sender, recipients) = {
            let envelope = envelope.lock();
            (envelope.get_sender()?, envelope.get_recipients())
        };
        let mut content = PhpArray::new();
        content.insert("subject", email.get_subject().map_or(Value::Null, string));

        if let Some(text) = text_body(email) {
            content.insert("text_body", string(text));
        }
        if let Some(html) = html_body(email) {
            content.insert("html_body", string(html));
        }

        // array_pop($replyTo): the last Reply-To
        if let Some(reply_to) = email.get_reply_to().last() {
            content.insert("reply_to", Value::Array(Self::format_address(reply_to)?));
        }

        let headers = Self::prepare_headers(email.get_headers())?;
        if !headers.is_empty() {
            content.insert("headers", Value::Array(headers));
        }

        if !email.get_attachments().is_empty() {
            content.insert("attachments", Value::Array(Self::get_attachments(email)?));
        }

        let mut payload = PhpArray::new();
        payload.insert("recipients", Self::format_addresses(&recipients)?);
        payload.insert("from", Value::Array(Self::format_address(&sender)?));
        payload.insert("content", Value::Array(content));

        Ok(payload)
    }

    /// `prepareHeaders($headers)`.
    fn prepare_headers(headers: &Headers) -> Result<PhpArray> {
        let mut headers_prepared = PhpArray::new();
        let mut tags = Vec::new();
        for (name, header) in headers.all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            if TagHeader::is(header) {
                if let Header::Unstructured(header) = header {
                    tags.push(header.get_value().to_vec());
                }
                continue;
            }

            headers_prepared.insert(header.get_name(), string(header.get_body_as_string()?));
        }
        if !tags.is_empty() {
            headers_prepared.insert("AhaSend-Tags", string(tags.join(&b","[..])));
        }

        Ok(headers_prepared)
    }

    /// `getAttachments($email)`.
    fn get_attachments(email: &Email) -> Result<PhpArray> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;

            let content_type = attachment_content_type(&attachment);
            let base64 = "text/plain" != content_type;
            let disposition = match headers.get_header_body("Content-Disposition") {
                Some(HeaderBody::Text(disposition)) => Some(disposition),
                _ => None,
            };

            let body = if base64 {
                base64::encode(&attachment.get_body()?).into_bytes()
            } else {
                attachment.get_body()?
            };

            let filename = attachment.get_filename().map(<[u8]>::to_vec);
            let mut att = PhpArray::new();
            att.insert("content_type", Value::from(content_type));
            att.insert("file_name", filename.clone().map_or(Value::Null, string));
            att.insert("data", string(body));
            att.insert("base64", Value::Bool(base64));

            if attachment.has_content_id() {
                att.insert("content_id", string(attachment.get_content_id()?));
            } else if disposition.as_deref() == Some(b"inline".as_slice()) {
                att.insert("content_id", filename.map_or(Value::Null, string));
            }

            attachments.push(Value::Array(att));
        }

        Ok(PhpArray::list(attachments))
    }

    /// `formatAddress($address)`.
    fn format_address(address: &Address) -> Result<PhpArray> {
        let mut formatted_address = PhpArray::new();
        formatted_address.insert("email", string(address.get_encoded_address()?));

        if truthy(address.get_name()) {
            formatted_address.insert("name", string(address.get_name()));
        }

        Ok(formatted_address)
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
impl PartialEq for AhaSendApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.api_key == other.api_key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for AhaSendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ahasend+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for AhaSendApiTransport {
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
            |_sent_message, email, envelope| self.do_send_api(&email, &envelope),
        )
    }
}

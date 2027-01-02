//! Port of Symfony\Component\Mailer\Bridge\Postal\Transport\PostalApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postal-mailer Transport/PostalApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, address_string, address_strings, at, get, html_body, message_or_content,
    status_and_array, string, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::Email;

/// `final class PostalApiTransport extends AbstractApiTransport`.
pub struct PostalApiTransport {
    api: AbstractApiTransport,
    api_token: String,
}

impl fmt::Debug for PostalApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $apiToken
        f.debug_struct("PostalApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Postal\\Transport\\PostalApiTransport";

const HEADERS_TO_BYPASS: [&str; 8] = [
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "content-type",
    "sender",
    "reply-to",
];

impl PostalApiTransport {
    /// `new PostalApiTransport($apiToken, $hostName, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        api_token: impl Into<String>,
        host_name: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        let api = AbstractApiTransport::new(client, dispatcher, logger)?;
        api.http.set_host(Some(host_name));
        Ok(Self {
            api,
            api_token: api_token.into(),
        })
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
        headers.insert("X-Server-API-Key", Value::from(self.api_token.as_str()));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}/api/v1/send/message", self.get_endpoint());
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
                    "Could not reach the remote Postal server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        let data = at(&result, "data");
        if 200 != status_code
            || matches!(at(&result, "status"), Value::String(status) if status.as_bytes() == b"error")
            || get(data, "message_id").is_null()
        {
            let message = match at(&result, "message") {
                Value::Null => get(data, "message"),
                message => message,
            };
            let message = message_or_content(message, &response)?;
            return Err(Error::http_transport(
                format!("Unable to send an email: {message} (code {status_code})."),
                response,
            ));
        }

        let message_id = text(get(data, "message_id"));
        sent_message.set_message_id(message_id);

        Ok(response)
    }

    fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("from", address_string(&sender)?);
        payload.insert(
            "to",
            address_strings(&AbstractApiTransport::get_recipients(email, envelope))?,
        );
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        let cc = email.get_cc();
        if !cc.is_empty() {
            payload.insert("cc", address_strings(&cc)?);
        }
        let bcc = email.get_bcc();
        if !bcc.is_empty() {
            payload.insert(
                "bcc",
                Value::Array(PhpArray::list(bcc.iter().map(|a| string(a.get_address())))),
            );
        }
        if let Some(text) = text_body(email) {
            payload.insert("plain_body", string(text));
        }
        if let Some(html) = html_body(email) {
            payload.insert("html_body", string(html));
        }
        let attachments = Self::prepare_attachments(email)?;
        if !attachments.is_empty() {
            payload.insert("attachments", Value::Array(PhpArray::list(attachments)));
        }
        let headers = Self::get_custom_headers(email)?;
        if !headers.is_empty() {
            payload.insert("headers", Value::Array(PhpArray::list(headers)));
        }
        if let Some(reply_to) = email.get_reply_to().first() {
            payload.insert("reply_to", address_string(reply_to)?);
        }

        Ok(payload)
    }

    fn prepare_attachments(email: &Email) -> Result<Vec<Value>> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let mut entry = PhpArray::new();
            entry.insert(
                "name",
                attachment.get_filename().map_or(Value::Null, string),
            );
            entry.insert("content_type", Value::from(attachment.get_content_type()));
            entry.insert("data", Value::from(base64::encode(&attachment.get_body()?)));
            attachments.push(Value::Array(entry));
        }

        Ok(attachments)
    }

    fn get_custom_headers(email: &Email) -> Result<Vec<Value>> {
        let mut headers = Vec::new();
        for (name, header) in email.get_headers().all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            let mut entry = PhpArray::new();
            entry.insert("key", Value::from(header.get_name()));
            entry.insert("value", string(header.get_body_as_string()?));
            headers.push(Value::Array(entry));
        }

        Ok(headers)
    }

    fn get_endpoint(&self) -> String {
        let host = self.api.http.host().unwrap_or_default();
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// `assertEquals()` of two transports: the same token and endpoint.
impl PartialEq for PostalApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.api_token == other.api_token && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for PostalApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "postal+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for PostalApiTransport {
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

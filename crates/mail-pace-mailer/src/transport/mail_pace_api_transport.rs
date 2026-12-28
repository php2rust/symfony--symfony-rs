//! Port of Symfony\Component\Mailer\Bridge\MailPace\Transport\MailPaceApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mail-pace-mailer Transport/MailPaceApiTransport.php

use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::TagHeader;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_content_type, attachment_filename, status_and_array, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\MailPace\\Transport\\MailPaceApiTransport";

/// `MailPaceApiTransport::HOST`.
const HOST: &str = "app.mailpace.com/api/v1";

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

/// `final class MailPaceApiTransport extends AbstractApiTransport`.
pub struct MailPaceApiTransport {
    api: AbstractApiTransport,
    key: String,
}

impl fmt::Debug for MailPaceApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("MailPaceApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

/// `implode(',', $this->stringifyAddresses($addresses))`.
fn joined_addresses(addresses: &[Address]) -> Result<Value> {
    let mut joined = Vec::new();
    for (i, address) in addresses.iter().enumerate() {
        if i > 0 {
            joined.push(b',');
        }
        joined.extend_from_slice(&address.to_string()?);
    }
    Ok(string(joined))
}

/// `$email->getTextBody()` / `getHtmlBody()` (`null` when not set).
fn body_value(body: Option<&Body>) -> Value {
    body.and_then(AbstractApiTransport::body_string)
        .map_or(Value::Null, string)
}

/// `implode($glue, $values)` of a PHP array value.
fn implode(glue: &str, values: &Value) -> String {
    match values {
        Value::Array(values) => values.values().map(text).collect::<Vec<_>>().join(glue),
        other => text(other),
    }
}

impl MailPaceApiTransport {
    /// `new MailPaceApiTransport($key, $client, $dispatcher, $logger)`.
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
        headers.insert("MailPace-Server-Token", Value::from(self.key.as_str()));
        headers.insert("Content-Type", Value::from("application/json"));
        headers.insert("User-Agent", Value::from("MailPace Symfony Mailer"));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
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
                    "Could not reach the remote MailPace endpoint.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let mut error_message = String::from("Unable to send an email: ");
            match (at(&result, "error"), at(&result, "errors")) {
                (error, _) if !error.is_null() => error_message.push_str(&text(error)),
                (_, Value::Array(errors)) => {
                    let errors: Vec<String> = errors
                        .iter()
                        .map(|(key, val)| {
                            format!("{}: {}", text(&key.to_value()), implode(" & ", val))
                        })
                        .collect();
                    error_message.push_str(&errors.join("; "));
                }
                (_, errors) if !errors.is_null() => error_message.push_str(&text(errors)),
                _ => error_message.push_str("unknown error"),
            }
            let _ = write!(error_message, " (code {status_code}).");
            return Err(Error::http_transport(error_message, response));
        }

        sent_message.set_message_id(text(at(&result, "id")));

        Ok(response)
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender or a header cannot be rendered.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("from", string(sender.to_string()?));
        payload.insert(
            "to",
            joined_addresses(&AbstractApiTransport::get_recipients(email, envelope))?,
        );
        payload.insert("cc", joined_addresses(&email.get_cc())?);
        payload.insert("bcc", joined_addresses(&email.get_bcc())?);
        payload.insert("replyto", joined_addresses(&email.get_reply_to())?);
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        payload.insert("textbody", body_value(email.get_text_body()));
        payload.insert("htmlbody", body_value(email.get_html_body()));
        payload.insert(
            "attachments",
            Value::Array(PhpArray::list(Self::get_attachments(email)?)),
        );

        let mut tags = Vec::new();
        let mut headers = Vec::new();
        for (name, header) in email.get_headers().all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            if TagHeader::is(header) {
                if let Header::Unstructured(tag) = header {
                    tags.push(string(tag.get_value()));
                }
                continue;
            }

            let mut entry = PhpArray::new();
            entry.insert("Name", Value::from(header.get_name()));
            entry.insert("Value", string(header.get_body_as_string()?));
            headers.push(Value::Array(entry));
        }
        payload.insert("tags", Value::Array(PhpArray::list(tags)));
        if !headers.is_empty() {
            payload.insert("Headers", Value::Array(PhpArray::list(headers)));
        }

        Ok(payload)
    }

    /// `getAttachments($email)`.
    fn get_attachments(email: &Email) -> Result<Vec<Value>> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let filename = attachment_filename(&attachment)?;
            let disposition = headers.get_header_body("Content-Disposition");

            let mut att = PhpArray::new();
            att.insert("name", filename.clone().map_or(Value::Null, string));
            att.insert("content", string(attachment.body_to_string()?));
            att.insert(
                "content_type",
                Value::from(attachment_content_type(&attachment)),
            );

            if matches!(disposition, Some(HeaderBody::Text(ref d)) if d.as_slice() == b"inline") {
                let mut cid = b"cid:".to_vec();
                if attachment.has_content_id() {
                    cid.extend_from_slice(attachment.get_content_id()?.as_bytes());
                } else {
                    cid.extend_from_slice(filename.as_deref().unwrap_or_default());
                }
                att.insert("cid", string(cid));
            }

            attachments.push(Value::Array(att));
        }

        Ok(attachments)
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
impl PartialEq for MailPaceApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MailPaceApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mailpace+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for MailPaceApiTransport {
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

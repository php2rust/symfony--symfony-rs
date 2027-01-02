//! Port of Symfony\Component\Mailer\Bridge\Postmark\Transport\PostmarkApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postmark-mailer Transport/PostmarkApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::abstract_transport::stringify_addresses;
use symfony_mailer::transport::api_support::{
    ResponseError, address_string, at, attachment_content_type, attachment_filename, body_value,
    status_and_array, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody};
use symfony_mime::{Address, Email};

use super::MessageStreamHeader;
use crate::event::PostmarkDeliveryEvent;

/// `PostmarkApiTransport::HOST`.
const HOST: &str = "api.postmarkapp.com";

/// `PostmarkApiTransport::CODE_INACTIVE_RECIPIENT`.
const CODE_INACTIVE_RECIPIENT: i64 = 406;

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Transport\\PostmarkApiTransport";

/// `class PostmarkApiTransport extends AbstractApiTransport`.
pub struct PostmarkApiTransport {
    api: AbstractApiTransport,
    key: String,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    message_stream: Option<String>,
}

impl fmt::Debug for PostmarkApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("PostmarkApiTransport")
            .field("endpoint", &self.get_endpoint())
            .field("message_stream", &self.message_stream)
            .finish_non_exhaustive()
    }
}

/// `implode(',', $this->stringifyAddresses($addresses))`.
fn implode_addresses(addresses: &[Address]) -> Result<Value> {
    Ok(string(stringify_addresses(addresses)?.join(&b","[..])))
}

impl PostmarkApiTransport {
    /// `new PostmarkApiTransport($key, $client, $dispatcher, $logger)`.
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
            api: AbstractApiTransport::new(client, dispatcher.clone(), logger)?
                .with_remote_templates(),
            key: key.into(),
            dispatcher,
            message_stream: None,
        })
    }

    /// `setMessageStream($messageStream)`.
    #[must_use]
    pub fn set_message_stream(mut self, message_stream: impl Into<String>) -> Self {
        self.message_stream = Some(message_stream.into());
        self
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
        headers.insert("X-Postmark-Server-Token", Value::from(self.key.as_str()));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("json", Value::Array(self.get_payload(email, envelope)?));
        let endpoint = if email.get_remote_template().is_some() {
            "/email/withTemplate"
        } else {
            "/email"
        };
        let url = format!("https://{}{endpoint}", self.get_endpoint());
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
                    "Could not reach the remote Postmark server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let error_code = match at(&result, "ErrorCode") {
                Value::Null => Value::from(0),
                code => code.clone(),
            };
            let error_message = match (at(&result, "Message"), at(&result, "message")) {
                (Value::Null, Value::Null) => format!("HTTP {status_code}"),
                (Value::Null, message) | (message, _) => text(message),
            };

            // Some delivery issues can be handled silently - route those through EventDispatcher
            if let Some(dispatcher) = &self.dispatcher
                && matches!(error_code, Value::Int(CODE_INACTIVE_RECIPIENT))
            {
                let mut event = PostmarkDeliveryEvent::new(
                    error_message,
                    CODE_INACTIVE_RECIPIENT,
                    email.get_headers().clone(),
                );
                dispatcher
                    .dispatch(&mut event, None)
                    .map_err(Error::from_throwable)?;

                return Ok(response);
            }

            return Err(Error::http_transport(
                format!(
                    "Unable to send an email: {error_message} (code {}).",
                    ops::to_int(&error_code)
                ),
                response,
            ));
        }

        sent_message.set_message_id(text(at(&result, "MessageID")));

        Ok(response)
    }

    /// `getPayload($email, $envelope)` (private; public here for
    /// upstream's `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, an address or header cannot be
    /// rendered, or the email has more than one tag.
    pub fn get_payload(&self, email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("From", address_string(&sender)?);
        payload.insert(
            "To",
            implode_addresses(&AbstractApiTransport::get_recipients(email, envelope))?,
        );
        payload.insert("Cc", implode_addresses(&email.get_cc())?);
        payload.insert("Bcc", implode_addresses(&email.get_bcc())?);
        payload.insert("ReplyTo", implode_addresses(&email.get_reply_to())?);
        Self::add_content(&mut payload, email)?;
        payload.insert("Attachments", Value::Array(Self::get_attachments(email)?));

        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            if let Some(opens) = tracking.get_opens() {
                payload.insert("TrackOpens", Value::Bool(opens));
            }
            if let Some(clicks) = tracking.get_clicks() {
                let links = if clicks { "HtmlAndText" } else { "None" };
                payload.insert("TrackLinks", Value::from(links));
            }
        }

        let mut metadata = PhpArray::new();
        let mut custom = Vec::new();
        for (name, header) in email.get_headers().all() {
            if [
                "from",
                "to",
                "cc",
                "bcc",
                "subject",
                "content-type",
                "sender",
                "reply-to",
                "date",
                "x-track",
            ]
            .contains(&name)
            {
                continue;
            }

            if TagHeader::is(header) {
                if !at(&payload, "Tag").is_null() {
                    return Err(Error::transport(
                        "Postmark only allows a single tag per email.",
                    ));
                }

                payload.insert("Tag", Self::header_value(header));

                continue;
            }

            if MetadataHeader::is(header) {
                metadata.insert(
                    MetadataHeader::get_key(header).unwrap_or_default(),
                    Self::header_value(header),
                );

                continue;
            }

            if MessageStreamHeader::is(header) {
                payload.insert("MessageStream", Self::header_value(header));

                continue;
            }

            let mut entry = PhpArray::new();
            entry.insert("Name", Value::from(header.get_name()));
            entry.insert("Value", string(header.get_body_as_string()?));
            custom.push(Value::Array(entry));
        }
        if !metadata.is_empty() {
            payload.insert("Metadata", Value::Array(metadata));
        }
        if !custom.is_empty() {
            payload.insert("Headers", Value::Array(PhpArray::list(custom)));
        }

        if let Some(message_stream) = &self.message_stream
            && at(&payload, "MessageStream").is_null()
        {
            payload.insert("MessageStream", Value::from(message_stream.as_str()));
        }

        Ok(payload)
    }

    /// The subject and the bodies of the email, or its remote template.
    fn add_content(payload: &mut PhpArray, email: &Email) -> Result<()> {
        let Some(template) = email.get_remote_template() else {
            payload.insert("Subject", email.get_subject().map_or(Value::Null, string));
            payload.insert(
                "TextBody",
                email.get_text_body().map_or(Value::Null, body_value),
            );
            payload.insert(
                "HtmlBody",
                email.get_html_body().map_or(Value::Null, body_value),
            );

            return Ok(());
        };

        if email.get_subject().is_some() {
            return Err(Error::invalid_argument(
                "Postmark does not support overriding the subject of a template; define the subject in the template itself.",
            ));
        }
        let reference = Value::from(template.get_reference());
        if !template.get_reference().is_empty()
            && template.get_reference().bytes().all(|c| c.is_ascii_digit())
        {
            payload.insert("TemplateId", Value::from(ops::to_int(&reference)));
        } else {
            payload.insert("TemplateAlias", reference);
        }
        payload.insert(
            "TemplateModel",
            if template.get_variables().is_empty() {
                Value::new_object(StdClass::default())
            } else {
                Value::Array(template.get_variables().clone())
            },
        );

        Ok(())
    }

    /// `$header->getValue()` of an `UnstructuredHeader`.
    fn header_value(header: &Header) -> Value {
        match header {
            Header::Unstructured(header) => string(header.get_value()),
            _ => Value::Null,
        }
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
            att.insert("Name", filename.clone().map_or(Value::Null, string));
            att.insert("Content", string(attachment.body_to_string()?));
            att.insert(
                "ContentType",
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
impl PartialEq for PostmarkApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.get_endpoint() == other.get_endpoint()
            && self.message_stream == other.message_stream
    }
}

impl fmt::Display for PostmarkApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "postmark+api://{}", self.get_endpoint())?;
        // $this->messageStream ? '?message_stream='.$this->messageStream : ''
        if let Some(message_stream) = &self.message_stream
            && !message_stream.is_empty()
            && message_stream != "0"
        {
            write!(f, "?message_stream={message_stream}")?;
        }
        Ok(())
    }
}

impl TransportInterface for PostmarkApiTransport {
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

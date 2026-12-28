//! Port of Symfony\Component\Mailer\Bridge\PufferPost\Transport\PufferPostApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/puffer-post-mailer Transport/PufferPostApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    at, attachment_base64, attachment_content_type, attachment_filename, body_value,
    decode_response, endpoint, get, is_inline, raw_content, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, AbstractTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::HeaderBody;
use symfony_mime::{Address, Email};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\PufferPost\\Transport\\PufferPostApiTransport";

const HOST: &str = "pufferpost.com";

/// Provider-specific options, set as headers so a plain `Email` carries
/// them and `send()` keeps working. The transport reads them into their own
/// payload fields and skips them when building the API's header map, so they
/// are never sent on as headers.
const METADATA: &str = "x-pufferpost-metadata";
const UNSUBSCRIBE_GROUP: &str = "x-pufferpost-unsubscribe-group";
const LOCALE: &str = "x-pufferpost-locale";
const TIMEZONE: &str = "x-pufferpost-timezone";

/// `final class PufferPostApiTransport extends AbstractApiTransport`.
pub struct PufferPostApiTransport {
    api: AbstractApiTransport,
    key: String,
}

impl fmt::Debug for PufferPostApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("PufferPostApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl PufferPostApiTransport {
    /// `new PufferPostApiTransport($key, $client, $dispatcher, $logger)`.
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
        // The API addresses one primary recipient per message, so a fan-out is
        // submitted as a batch: one request, one message per To address, each
        // accepted or rejected on its own.
        let mut body = PhpArray::new();
        body.insert("messages", Self::get_payload(email, envelope)?);
        let mut options = PhpArray::new();
        options.insert("auth_bearer", Value::from(self.key.as_str()));
        options.insert("json", Value::Array(body));
        let url = format!("https://{}/api/v1/messages/batch", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        let (response, status_code, result) = decode_response(response, "PufferPost")?;

        if 200 != status_code && 202 != status_code {
            let error = match get(at(&result, "error"), "message") {
                Value::Null => raw_content(&response)?,
                message => text(message),
            };
            return Err(Error::http_transport(
                format!("Unable to send an email: {error} (code {status_code})."),
                response,
            ));
        }

        // A batch answers 200 even when individual messages were refused, so
        // surface the first rejection rather than reporting a send that never
        // happened.
        let items = at(&result, "data");
        if let Value::Array(items) = items {
            for item in items.values() {
                if !matches!(get(item, "status"), Value::String(status) if status.as_bytes() == b"accepted")
                {
                    let error = match get(get(item, "error"), "message") {
                        Value::Null => "the message was rejected".to_owned(),
                        message => text(message),
                    };
                    return Err(Error::http_transport(
                        format!("Unable to send an email: {error} (code {status_code})."),
                        response,
                    ));
                }
            }
        }

        // A fan-out produces one id per recipient; SentMessage holds a single
        // value, so keep the first and leave the rest to the batch response the
        // caller can read.
        let id = get(get(items, 0), "id");
        if !id.is_null() {
            sent_message.set_message_id(text(id));
        }

        Ok(response)
    }

    /// `getPayload($email, $envelope)`: one message per recipient.
    fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<Value> {
        let shared = Self::shared_payload(email, envelope)?;

        // The envelope is the delivery truth: framework.mailer.envelope.recipients
        // rewrites it and not the headers, so honouring the headers here would
        // ignore a staging redirect and mail real customers. Cc and Bcc ride on
        // the first message only, because each item is an independent email and
        // repeating them would deliver a copy per recipient.
        let mut recipients = AbstractApiTransport::get_recipients(email, envelope);
        let envelope_recipients = envelope.lock().get_recipients();
        let mut copies = [
            (
                "cc",
                Self::address_list(&email.get_cc(), &envelope_recipients)?,
            ),
            (
                "bcc",
                Self::address_list(&email.get_bcc(), &envelope_recipients)?,
            ),
        ];
        if recipients.is_empty() {
            // Nothing but Cc/Bcc: every envelope recipient becomes its own
            // message instead, so the send is not silently empty.
            recipients = envelope_recipients;
            for (_, addresses) in &mut copies {
                addresses.clear();
            }
        }

        let mut messages = Vec::with_capacity(recipients.len());
        for (index, recipient) in recipients.iter().enumerate() {
            let mut message = PhpArray::new();
            message.insert("to", string(recipient.to_string()?));
            for (key, value) in shared.iter() {
                message.insert(key.clone(), value.clone());
            }
            if index == 0 {
                for (key, addresses) in &copies {
                    if !addresses.is_empty() {
                        message.insert(*key, Value::Array(PhpArray::list(addresses.clone())));
                    }
                }
            }
            messages.push(Value::Array(message));
        }

        Ok(Value::Array(PhpArray::list(messages)))
    }

    /// The `$shared` of `getPayload()`: what each message has.
    fn shared_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        // The visible sender, which the API matches against a verified sender
        // identity. The envelope sender resolves to Sender or Return-Path first,
        // so it can be a bounce address the API would refuse.
        let from = match email.get_from().into_iter().next() {
            Some(from) => from,
            None => envelope.lock().get_sender()?,
        };
        let mut shared = PhpArray::new();
        shared.insert("from", string(from.to_string()?));

        // A stored template renders server side, and the API refuses a message
        // that carries both a template and inline content, so the body is sent
        // only when no template was asked for. RemoteTemplateEmail already
        // forbids a text or HTML part alongside a template; the subject is the
        // one piece it cannot refuse, so reject it here rather than dropping it
        // silently.
        if let Some(template) = email.get_remote_template() {
            if email.get_subject().is_some() {
                return Err(Error::invalid_argument(
                    "PufferPost does not support overriding the subject of a template; define the subject in the template itself.",
                ));
            }
            shared.insert("templateId", Value::from(template.get_reference()));
            if !template.get_variables().is_empty() {
                shared.insert("data", Value::Array(template.get_variables().clone()));
            }
        } else {
            if let Some(subject) = email.get_subject() {
                shared.insert("subject", string(subject));
            }
            if let Some(text) = email.get_text_body() {
                shared.insert("text", body_value(text));
            }
            if let Some(html) = email.get_html_body() {
                shared.insert("html", body_value(html));
            }
        }

        if let Some(metadata) = Self::json_option(email, METADATA)? {
            shared.insert("metadata", Value::Array(metadata));
        }
        for (header, field) in [
            (UNSUBSCRIBE_GROUP, "unsubscribeGroup"),
            (LOCALE, "locale"),
            (TIMEZONE, "timezone"),
        ] {
            if let Some(value) = Self::option(email, header) {
                shared.insert(field, string(value));
            }
        }

        // The API carries a single reply-to; the rest cannot be passed as a raw
        // Reply-To header because the headers map is allow-listed to X- names and
        // would refuse the message.
        if let Some(reply_to) = email.get_reply_to().first() {
            shared.insert("replyTo", string(reply_to.to_string()?));
        }
        let attachments = Self::get_attachments(email)?;
        if !attachments.is_empty() {
            shared.insert("attachments", Value::Array(PhpArray::list(attachments)));
        }

        // Only custom X- headers; anything else is either carried by a payload
        // field or rejected by the API. The provider's own options are consumed
        // above.
        let mut headers = PhpArray::new();
        for (name, header) in email.get_headers().all() {
            if name.starts_with("x-") && !name.starts_with("x-pufferpost-") {
                headers.insert(header.get_name(), string(header.get_body_as_string()?));
            }
        }
        if !headers.is_empty() {
            shared.insert("headers", Value::Array(headers));
        }

        Ok(shared)
    }

    /// `option($email, $name)`.
    fn option(email: &Email, name: &str) -> Option<Vec<u8>> {
        match email.get_headers().get_header_body(name) {
            Some(HeaderBody::Text(body)) if !body.is_empty() => Some(body),
            _ => None,
        }
    }

    /// `jsonOption($email, $name)`: a JSON-valued option. A malformed value is
    /// an error rather than a silent drop: sending the message without its
    /// render variables would deliver a half-rendered template.
    fn json_option(email: &Email, name: &str) -> Result<Option<PhpArray>> {
        let Some(raw) = Self::option(email, name) else {
            return Ok(None);
        };
        match json::decode_assoc(&raw, 512, false) {
            Ok(Value::Array(decoded)) => Ok(Some(decoded)),
            _ => Err(Error::transport(format!(
                "The \"{name}\" header must contain a JSON object."
            ))),
        }
    }

    /// `addressList($addresses, $envelope)`: Cc/Bcc addresses, dropped when
    /// the envelope no longer carries them, so a redirected envelope does not
    /// keep mailing the original copy recipients.
    fn address_list(addresses: &[Address], allowed: &[Address]) -> Result<Vec<Value>> {
        let mut list = Vec::new();
        for address in addresses {
            if allowed
                .iter()
                .any(|allowed| allowed.get_address() == address.get_address())
            {
                list.push(string(address.to_string()?));
            }
        }
        Ok(list)
    }

    /// `getAttachments($email)`: the API has no `Content-ID` support, so an
    /// inline part would arrive as a plain attachment and its `cid:`
    /// reference would break; it is refused.
    fn get_attachments(email: &Email) -> Result<Vec<Value>> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            if is_inline(&attachment)? {
                return Err(Error::transport(
                    "PufferPost does not support inline (cid-embedded) attachments; attach the file or host the image at a URL instead.",
                ));
            }

            let mut item = PhpArray::new();
            item.insert(
                "filename",
                attachment_filename(&attachment)?.map_or(Value::Null, string),
            );
            item.insert(
                "contentType",
                Value::from(attachment_content_type(&attachment)),
            );
            item.insert("content", attachment_base64(&attachment)?);
            attachments.push(Value::Array(item));
        }

        Ok(attachments)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(&self.api.http, HOST)
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for PufferPostApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for PufferPostApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pufferpost+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for PufferPostApiTransport {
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

    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        Some(&self.api.http.base)
    }
}

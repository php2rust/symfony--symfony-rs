//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Transport\MandrillApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailchimp-mailer Transport/MandrillApiTransport.php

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
    ResponseError, at, attachment_content_type, get, message_or_content, status_and_array, string,
    text,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, RemoteTemplateEmailExt as _, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody};
use symfony_mime::{Address, Email};

/// `MandrillApiTransport::HOST` (and `MandrillHttpTransport::HOST`).
const HOST: &str = "mandrillapp.com";

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Transport\\MandrillApiTransport";

/// The headers `getPayload()` does not send as headers.
const SKIPPED_HEADERS: [&str; 9] = [
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "content-type",
    "x-mc-subaccount",
    "x-mc-returnpathdomain",
    "x-track",
];

/// `getEndpoint()` of the Mandrill transports.
pub(super) fn endpoint(host: Option<String>, port: Option<i64>) -> String {
    let host = host
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| HOST.to_owned());
    match port {
        Some(port) if port != 0 => format!("{host}:{port}"),
        _ => host,
    }
}

/// The `HttpTransportException` of a response that is not a `200`.
pub(super) fn error_response(result: &PhpArray, status_code: i64, response: Response) -> Error {
    let message = match message_or_content(at(result, "message"), &response) {
        Ok(message) => message,
        Err(e) => return e,
    };
    let code = match at(result, "code") {
        Value::Null => status_code,
        code => ops::to_int(code),
    };
    Error::http_transport(
        format!("Unable to send an email: {message} (code {code})."),
        response,
    )
}

/// The reasons when Mandrill sends the email to no recipient, and another
/// provider can try it.
fn rejection_reasons(result: &PhpArray) -> Vec<String> {
    let mut failures = Vec::new();
    for recipient in result.values() {
        let status = text(get(recipient, "status"));
        let reason = match get(recipient, "reject_reason") {
            _ if status == "invalid" => status.clone(),
            Value::Null => "rejected".to_owned(),
            reason => text(reason),
        };

        // Recipients who bounced, complained or unsubscribed must not get the email from another provider
        if !["rejected", "invalid"].contains(&status.as_str())
            || ["hard-bounce", "soft-bounce", "spam", "unsub", "custom"].contains(&reason.as_str())
        {
            return Vec::new();
        }

        if !failures.contains(&reason) {
            failures.push(reason);
        }
    }
    failures
}

/// `class MandrillApiTransport extends AbstractApiTransport`.
pub struct MandrillApiTransport {
    api: AbstractApiTransport,
    key: String,
}

impl fmt::Debug for MandrillApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("MandrillApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

/// `$header->getValue()` of an `UnstructuredHeader`.
fn header_value(header: &Header) -> Vec<u8> {
    match header {
        Header::Unstructured(header) => header.get_value().to_vec(),
        _ => Vec::new(),
    }
}

/// `$payload['message'][$key][] = $value`.
fn push(message: &mut PhpArray, key: &str, value: Value) {
    let mut list = match message.get(&Key::from(key)) {
        Some(Value::Array(list)) => list.clone(),
        _ => PhpArray::new(),
    };
    // a list built by appends: the next key is always free
    list.push(value).ok();
    message.insert(key, Value::Array(list));
}

impl MandrillApiTransport {
    /// `new MandrillApiTransport($key, $client, $dispatcher, $logger)`.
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
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(self.get_payload(email, envelope)?));
        let endpoint = if email.get_remote_template().is_some() {
            "send-template"
        } else {
            "send"
        };
        let url = format!(
            "https://{}/api/1.0/messages/{endpoint}.json",
            self.get_endpoint()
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
                    "Could not reach the remote Mandrill server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            return Err(error_response(&result, status_code, response));
        }

        let failures = rejection_reasons(&result);
        if !failures.is_empty() {
            return Err(Error::http_transport(
                format!(
                    "Unable to send an email: Mandrill rejected all recipients ({}).",
                    failures.join(", ")
                ),
                response,
            ));
        }

        // reset($result)
        let first_recipient = result.values().next().unwrap_or(&Value::Null);
        sent_message.set_message_id(text(get(first_recipient, "_id")));

        Ok(response)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(self.api.http.host(), self.api.http.port())
    }

    /// `getPayload($email, $envelope)` (private; public here for
    /// upstream's `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, or a header or attachment cannot
    /// be rendered.
    #[expect(clippy::too_many_lines, reason = "one method, as upstream")]
    pub fn get_payload(&self, email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let template = email.get_remote_template();
        let sender = envelope.lock().get_sender()?;
        let mut message = PhpArray::new();
        message.insert(
            "html",
            email
                .get_html_body()
                .and_then(AbstractApiTransport::body_string)
                .map_or(Value::Null, string),
        );
        message.insert(
            "text",
            email
                .get_text_body()
                .and_then(AbstractApiTransport::body_string)
                .map_or(Value::Null, string),
        );
        if template.is_none() || email.get_subject().is_some() {
            message.insert("subject", email.get_subject().map_or(Value::Null, string));
        }
        message.insert("from_email", string(sender.get_address()));
        message.insert(
            "to",
            Value::Array(Self::get_recipients_payload(email, envelope)),
        );

        if let Some(template) = template {
            for (name, content) in template.get_variables() {
                let mut variable = PhpArray::new();
                variable.insert("name", Value::from(name.clone()));
                variable.insert("content", content.clone());
                push(&mut message, "global_merge_vars", Value::Array(variable));
            }
        }

        if let Some(subaccount) = email.get_headers().get("X-MC-Subaccount") {
            message.insert("subaccount", string(subaccount.get_body_as_string()?));
        }

        if let Some(domain) = email.get_headers().get("X-MC-ReturnPathDomain") {
            message.insert("return_path_domain", string(domain.get_body_as_string()?));
        }

        if !sender.get_name().is_empty() {
            message.insert("from_name", string(sender.get_name()));
        }

        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let disposition = match headers.get_header_body("Content-Disposition") {
                Some(HeaderBody::Text(disposition)) => Some(disposition),
                _ => None,
            };

            let mut att = PhpArray::new();
            att.insert("content", string(attachment.body_to_string()?));
            att.insert("type", Value::from(attachment_content_type(&attachment)));

            if let Some(name) = headers
                .get_header_parameter("Content-Disposition", "name")?
                .filter(|name| !name.is_empty() && name.as_slice() != b"0")
            {
                att.insert("name", string(name));
            }

            if disposition.as_deref() == Some(b"inline".as_slice()) {
                if attachment.has_content_id() {
                    att.insert("name", string(attachment.get_content_id()?));
                }
                push(&mut message, "images", Value::Array(att));
            } else {
                push(&mut message, "attachments", Value::Array(att));
            }
        }

        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            for (field, flag) in [
                ("track_opens", tracking.get_opens()),
                ("track_clicks", tracking.get_clicks()),
            ] {
                if let Some(flag) = flag {
                    message.insert(field, Value::Bool(flag));
                }
            }
        }

        for (name, header) in email.get_headers().all() {
            if SKIPPED_HEADERS.contains(&name) {
                continue;
            }

            if TagHeader::is(header) {
                // array_merge($payload['message']['tags'] ?? [], explode(',', $header->getValue()))
                for tag in header_value(header).split(|&b| b == b',') {
                    push(&mut message, "tags", string(tag));
                }
                continue;
            }

            if let Some(key) = MetadataHeader::get_key(header) {
                let mut metadata = match message.get(&Key::from("metadata")) {
                    Some(Value::Array(metadata)) => metadata.clone(),
                    _ => PhpArray::new(),
                };
                metadata.insert(
                    Key::from_bytes(key.as_bytes()),
                    string(header_value(header)),
                );
                message.insert("metadata", Value::Array(metadata));
                continue;
            }

            let mut headers = match message.get(&Key::from("headers")) {
                Some(Value::Array(headers)) => headers.clone(),
                _ => PhpArray::new(),
            };
            headers.insert(
                Key::from_bytes(header.get_name().as_bytes()),
                string(header.get_body_as_string()?),
            );
            message.insert("headers", Value::Array(headers));
        }

        let mut payload = PhpArray::new();
        payload.insert("key", Value::from(self.key.as_str()));
        payload.insert("message", Value::Array(message));
        if let Some(template) = template {
            payload.insert("template_name", Value::from(template.get_reference()));
            payload.insert("template_content", Value::Array(PhpArray::new()));
        }

        Ok(payload)
    }

    /// `getRecipientsPayload($email, $envelope)`.
    ///
    /// `Envelope::setRecipients()` copies the addresses, so they are also
    /// compared by value, except "To" addresses. Upstream's
    /// `in_array($recipient, $email->getBcc(), true)` identity check (an
    /// envelope made from the message's headers) has no equivalent here:
    /// addresses are values.
    fn get_recipients_payload(email: &Email, envelope: &EnvelopeRef) -> PhpArray {
        let to: Vec<Vec<u8>> = email
            .get_to()
            .iter()
            .map(|address| address.get_address().to_vec())
            .collect();
        // array_diff(..., $to)
        let not_to = |addresses: Vec<Address>| -> Vec<Vec<u8>> {
            addresses
                .iter()
                .map(|address| address.get_address().to_vec())
                .filter(|address| !to.contains(address))
                .collect()
        };
        let bcc = not_to(email.get_bcc());
        let cc = not_to(email.get_cc());

        let mut recipients = Vec::new();
        let envelope_recipients = envelope.lock().get_recipients();
        for recipient in envelope_recipients {
            let address = recipient.get_address().to_vec();
            let recipient_type = if bcc.contains(&address) {
                "bcc"
            } else if cc.contains(&address) {
                "cc"
            } else {
                "to"
            };

            let mut recipient_payload = PhpArray::new();
            recipient_payload.insert("email", string(address));
            recipient_payload.insert("type", Value::from(recipient_type));
            if !recipient.get_name().is_empty() {
                recipient_payload.insert("name", string(recipient.get_name()));
            }
            recipients.push(Value::Array(recipient_payload));
        }

        PhpArray::list(recipients)
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for MandrillApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MandrillApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mandrill+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for MandrillApiTransport {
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

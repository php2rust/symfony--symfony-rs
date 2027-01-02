//! Port of Symfony\Component\Mailer\Bridge\Azure\Transport\AzureApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-mailer Transport/AzureApiTransport.php

use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use hmac::{Hmac, KeyInit, Mac};
use php2rs_compatibility_tools::value::{PhpArray, Value, base64, clock, datetime};
use psr_log::LoggerInterface;
use sha2::{Digest, Sha256};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    at, attachment_content_type, attachment_filename, combined_tracking, get, inline_content_id,
    raw_content, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::HeaderBody;
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Azure\\Transport\\AzureApiTransport";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `getMessageCustomHeaders()`'s `$headersToBypass`.
const HEADERS_TO_BYPASS: [&str; 15] = [
    "x-ms-client-request-id",
    "operation-id",
    "authorization",
    "x-ms-content-sha256",
    "received",
    "dkim-signature",
    "content-transfer-encoding",
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "content-type",
    "reply-to",
    "x-track",
];

/// `final class AzureApiTransport extends AbstractApiTransport`.
pub struct AzureApiTransport {
    api: AbstractApiTransport,
    key: String,
    resource_name: String,
    disable_tracking: bool,
    api_version: String,
}

impl fmt::Debug for AzureApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("AzureApiTransport")
            .field("resource_name", &self.resource_name)
            .field("disable_tracking", &self.disable_tracking)
            .field("api_version", &self.api_version)
            .finish_non_exhaustive()
    }
}

/// `$addressStringifier`.
fn address_value(address: &Address) -> Value {
    let mut stringified = PhpArray::new();
    stringified.insert("address", string(address.get_address()));
    let name = address.get_name();
    if !name.is_empty() {
        stringified.insert("displayName", string(name));
    }
    Value::Array(stringified)
}

fn address_values(addresses: &[Address]) -> Value {
    Value::Array(PhpArray::list(addresses.iter().map(address_value)))
}

/// `$email->getHtmlBody()` / `getTextBody()` (`null` when not set).
fn body_value(body: Option<&Body>) -> Value {
    body.and_then(AbstractApiTransport::body_string)
        .map_or(Value::Null, string)
}

/// `getPriorityLevel($priority)`.
fn priority_level(priority: i64) -> Value {
    match priority {
        1 => Value::from("highest"),
        2 => Value::from("high"),
        3 => Value::from("normal"),
        4 => Value::from("low"),
        5 => Value::from("lowest"),
        _ => Value::Null,
    }
}

/// `json_encode($payload)`.
fn json_encode(payload: &PhpArray) -> String {
    php2rs_compatibility_tools::value::json::encode(&Value::Array(payload.clone()), 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `generateContentHash($content)`: `base64_encode(hash('sha256', $content,
/// true))`.
fn content_hash(content: &[u8]) -> String {
    base64::encode(&Sha256::digest(content))
}

/// `generateMessageId()`: a random version 4 UUID.
fn generate_message_id() -> Result<String> {
    let mut data = [0u8; 16];
    getrandom::fill(&mut data).map_err(|e| {
        Error::new(
            Class::Other(vec!["Random\\RandomException".to_owned()]),
            format!("Cannot gather sufficient random data: {e}"),
        )
    })?;
    data[6] = data[6] & 0x0f | 0x40;
    data[8] = data[8] & 0x3f | 0x80;
    let mut hex = String::with_capacity(32);
    for byte in data {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

impl AzureApiTransport {
    /// `new AzureApiTransport($key, $resourceName, $disableTracking,
    /// $apiVersion, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// The `\Exception` for a resource name that ends with a dot, and what
    /// `HttpClient::create()` throws.
    pub fn new(
        key: impl Into<String>,
        resource_name: impl Into<String>,
        disable_tracking: bool,
        api_version: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        let resource_name = resource_name.into();
        if resource_name.ends_with('.') {
            return Err(Error::new(
                Class::Other(vec!["Exception".to_owned()]),
                "Resource name must not end with a dot \".\".",
            ));
        }

        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            key: key.into(),
            resource_name,
            disable_tracking,
            api_version: api_version.into(),
        })
    }

    /// `new AzureApiTransport($key, $resourceName)`: no tracking change,
    /// API version `2023-03-31`, the default client.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_defaults(key: &str, resource_name: &str) -> Result<Self> {
        Self::new(key, resource_name, false, "2023-03-31", None, None, None)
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
        let endpoint = format!(
            "{}/emails:send?api-version={}",
            self.get_azure_cs_endpoint(),
            self.api_version
        );
        let payload = self.get_payload(email, envelope)?;

        let mut options = PhpArray::new();
        options.insert("body", Value::from(json_encode(&payload)));
        options.insert("headers", Value::Array(self.get_signed_headers(&payload)?));
        let url = format!("https://{endpoint}");
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Azure server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 202 != status_code {
            return Err(match response.to_array(false) {
                Ok(result)
                    if get(at(&result, "error"), "code").is_null()
                        || get(at(&result, "error"), "message").is_null() =>
                {
                    let content = raw_content(&response)?;
                    Error::http_transport(
                        format!("Unable to send an email: {content} (code {status_code})."),
                        response,
                    )
                    .with_code(status_code)
                }
                Ok(result) => {
                    let error = at(&result, "error");
                    Error::http_transport(
                        format!(
                            "Unable to send an email (.{}): {}",
                            text(get(error, "code")),
                            text(get(error, "message"))
                        ),
                        response,
                    )
                    .with_code(status_code)
                }
                Err(e) if e.is_a(DECODING) => {
                    let content = response
                        .get_content(false)
                        .map_or_default(|c| c.to_string_lossy().into_owned());
                    Error::http_transport(
                        format!("Unable to send an email: {content} (code {status_code})."),
                        response,
                    )
                    .with_previous(Arc::new(e))
                }
                Err(e) => Error::from_throwable(Box::new(e)),
            });
        }

        let content = response
            .get_content(false)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        let id = match php2rs_compatibility_tools::value::json::decode_assoc(
            content.as_bytes(),
            512,
            false,
        ) {
            Ok(Value::Array(result)) => text(at(&result, "id")),
            _ => String::new(),
        };
        sent_message.set_message_id(id);

        Ok(response)
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender or a header cannot be rendered.
    pub fn get_payload(&self, email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;

        let mut content = PhpArray::new();
        content.insert("html", body_value(email.get_html_body()));
        content.insert("plainText", body_value(email.get_text_body()));
        content.insert("subject", email.get_subject().map_or(Value::Null, string));
        let mut recipients = PhpArray::new();
        recipients.insert(
            "to",
            address_values(&AbstractApiTransport::get_recipients(email, envelope)),
        );
        let cc = email.get_cc();
        if !cc.is_empty() {
            recipients.insert("cc", address_values(&cc));
        }
        let bcc = email.get_bcc();
        if !bcc.is_empty() {
            recipients.insert("bcc", address_values(&bcc));
        }
        let headers = Self::get_message_custom_headers(email)?;

        let mut data = PhpArray::new();
        data.insert("content", Value::Array(content));
        data.insert("recipients", Value::Array(recipients));
        data.insert("senderAddress", string(sender.get_address()));
        data.insert(
            "attachments",
            Value::Array(PhpArray::list(Self::get_message_attachments(email)?)),
        );
        data.insert(
            "userEngagementTrackingDisabled",
            Value::from(
                combined_tracking(email.get_headers())
                    .map_or(self.disable_tracking, |tracking| !tracking),
            ),
        );
        data.insert(
            "headers",
            if headers.is_empty() {
                Value::Null
            } else {
                Value::Array(headers)
            },
        );
        data.insert("importance", priority_level(email.get_priority()));
        let reply_to = email.get_reply_to();
        if !reply_to.is_empty() {
            data.insert("replyTo", address_values(&reply_to));
        }

        Ok(data)
    }

    /// `getMessageAttachments($email)`.
    fn get_message_attachments(email: &Email) -> Result<Vec<Value>> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let disposition = headers.get_header_body("Content-Disposition");

            let mut att = PhpArray::new();
            att.insert(
                "name",
                attachment_filename(&attachment)?.map_or(Value::Null, string),
            );
            att.insert(
                "contentInBase64",
                Value::from(base64::encode(&attachment.get_body()?)),
            );
            att.insert(
                "contentType",
                Value::from(attachment_content_type(&attachment)),
            );
            if matches!(disposition, Some(HeaderBody::Text(ref d)) if d.as_slice() == b"inline") {
                att.insert("contentId", string(inline_content_id(&attachment)?));
            }
            attachments.push(Value::Array(att));
        }

        Ok(attachments)
    }

    /// `getAzureCSEndpoint()`.
    fn get_azure_cs_endpoint(&self) -> String {
        let host = self
            .api
            .http
            .host()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| format!("{}.communication.azure.com", self.resource_name));
        // the endpoint is part of the signature and HTTP clients leave the default port out of the "Host" header
        match self.api.http.port() {
            Some(port) if port != 0 && port != 443 => format!("{host}:{port}"),
            _ => host,
        }
    }

    /// `generateAuthenticationSignature($content)`.
    fn generate_authentication_signature(&self, content: &str) -> Result<String> {
        let key = base64::decode(self.key.as_bytes());
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&key)
            .map_err(|e| Error::new(Class::Other(vec!["ValueError".to_owned()]), e.to_string()))?;
        mac.update(content.as_bytes());
        Ok(base64::encode(&mac.finalize().into_bytes()))
    }

    /// `getSignedHeaders($payload)`.
    fn get_signed_headers(&self, payload: &PhpArray) -> Result<PhpArray> {
        let verb = "POST";
        let utc_now = datetime::gmdate("D, d M Y H:i:s \\G\\M\\T", clock::time());
        let content_hash = content_hash(json_encode(payload).as_bytes());
        let endpoint = self.get_azure_cs_endpoint();
        let host = endpoint.replace("https://", "");
        let url_path_and_query = format!("/emails:send?api-version={}", self.api_version);
        let string_to_sign =
            format!("{verb}\n{url_path_and_query}\n{utc_now};{host};{content_hash}");
        let signature = self.generate_authentication_signature(&string_to_sign)?;
        let message_id = generate_message_id()?;

        let mut headers = PhpArray::new();
        headers.insert("Content-Type", Value::from("application/json"));
        headers.insert("repeatability-request-id", Value::from(message_id.as_str()));
        headers.insert("Operation-Id", Value::from(message_id.as_str()));
        headers.insert("repeatability-first-sent", Value::from(utc_now.as_str()));
        headers.insert("x-ms-date", Value::from(utc_now.as_str()));
        headers.insert("x-ms-content-sha256", Value::from(content_hash.as_str()));
        headers.insert("x-ms-client-request-id", Value::from(message_id.as_str()));
        headers.insert(
            "Authorization",
            Value::from(format!(
                "HMAC-SHA256 SignedHeaders=x-ms-date;host;x-ms-content-sha256&Signature={signature}"
            )),
        );

        Ok(headers)
    }

    /// `getMessageCustomHeaders($email)`.
    fn get_message_custom_headers(email: &Email) -> Result<PhpArray> {
        let mut headers = PhpArray::new();
        for (name, header) in email.get_headers().all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }
            headers.insert(header.get_name(), string(header.get_body_as_string()?));
        }

        Ok(headers)
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for AzureApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.resource_name == other.resource_name
            && self.disable_tracking == other.disable_tracking
            && self.api_version == other.api_version
            && self.api.http.host() == other.api.http.host()
    }
}

impl fmt::Display for AzureApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "azure+api://{}", self.get_azure_cs_endpoint())
    }
}

impl TransportInterface for AzureApiTransport {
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

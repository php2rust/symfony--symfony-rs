//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Transport\MailjetApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-mailer Transport/MailjetApiTransport.php

use std::fmt;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOL, filter_var};
use php2rs_compatibility_tools::value::{PhpArray, Value, json, ops};
use psr_log::LoggerInterface;
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_filename, get, html_body, status_and_array, string, text,
    text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{
    EnvelopeRef, RemoteTemplate, RemoteTemplateEmail, RemoteTemplateEmailExt as _, SentMessage,
    SharedMessage,
};
use symfony_mime::header::HeaderBody;
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Transport\\MailjetApiTransport";

/// `HOST`.
const HOST: &str = "api.mailjet.com";
/// `API_VERSION`.
const API_VERSION: &str = "3.1";
/// `FORBIDDEN_HEADERS`.
const FORBIDDEN_HEADERS: [&str; 27] = [
    "date",
    "x-csa-complaints",
    "message-id",
    "x-mj-statisticscontactslistid",
    "domainkey-status",
    "received-spf",
    "authentication-results",
    "received",
    "from",
    "sender",
    "subject",
    "to",
    "cc",
    "bcc",
    "reply-to",
    "return-path",
    "delivered-to",
    "dkim-signature",
    "x-feedback-id",
    "x-mailjet-segmentation",
    "list-id",
    "x-mj-mid",
    "x-mj-errormessage",
    "x-mailjet-debug",
    "user-agent",
    "x-mailer",
    "x-mj-workflowid",
];

/// How `castCustomHeader()` casts a header body.
#[derive(Clone, Copy)]
enum Cast {
    Bool,
    Int,
    Json,
    String,
    TemplateErrorReporting,
}

/// `HEADER_TO_MESSAGE`: the headers that become message fields.
const HEADER_TO_MESSAGE: [(&str, &str, Cast); 12] = [
    ("x-mj-templatelanguage", "TemplateLanguage", Cast::Bool),
    ("x-mj-templateid", "TemplateID", Cast::Int),
    (
        "x-mj-templateerrorreporting",
        "TemplateErrorReporting",
        Cast::TemplateErrorReporting,
    ),
    (
        "x-mj-templateerrordeliver",
        "TemplateErrorDeliver",
        Cast::Bool,
    ),
    ("x-mj-vars", "Variables", Cast::Json),
    ("x-mj-customid", "CustomID", Cast::String),
    ("x-mj-eventpayload", "EventPayload", Cast::String),
    ("x-mailjet-campaign", "CustomCampaign", Cast::String),
    (
        "x-mailjet-deduplicatecampaign",
        "DeduplicateCampaign",
        Cast::Bool,
    ),
    ("x-mailjet-prio", "Priority", Cast::Int),
    ("x-mailjet-trackclick", "TrackClicks", Cast::String),
    ("x-mailjet-trackopen", "TrackOpens", Cast::String),
];

/// `class MailjetApiTransport extends AbstractApiTransport`.
pub struct MailjetApiTransport {
    api: AbstractApiTransport,
    public_key: String,
    private_key: String,
    sandbox: bool,
}

impl fmt::Debug for MailjetApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $privateKey
        f.debug_struct("MailjetApiTransport")
            .field("public_key", &self.public_key)
            .field("endpoint", &self.get_endpoint())
            .field("sandbox", &self.sandbox)
            .finish_non_exhaustive()
    }
}

/// The `FILTER_VALIDATE_EMAIL` pattern of PHP 8.4 (`ext/filter`,
/// `php_filter_validate_email()`, without `FILTER_FLAG_EMAIL_UNICODE`),
/// based on a regex by Michael Rushton:
///
/// Copyright © Michael Rushton 2009-10
/// <http://squiloople.com/>
/// Feel free to use and redistribute this code. But please keep this copyright notice.
const EMAIL_PATTERN: &str = r"/^(?!(?:(?:\x22?\x5C[\x00-\x7E]\x22?)|(?:\x22?[^\x5C\x22]\x22?)){255,})(?!(?:(?:\x22?\x5C[\x00-\x7E]\x22?)|(?:\x22?[^\x5C\x22]\x22?)){65,}@)(?:(?:[\x21\x23-\x27\x2A\x2B\x2D\x2F-\x39\x3D\x3F\x5E-\x7E]+)|(?:\x22(?:[\x01-\x08\x0B\x0C\x0E-\x1F\x21\x23-\x5B\x5D-\x7F]|(?:\x5C[\x00-\x7F]))*\x22))(?:\.(?:(?:[\x21\x23-\x27\x2A\x2B\x2D\x2F-\x39\x3D\x3F\x5E-\x7E]+)|(?:\x22(?:[\x01-\x08\x0B\x0C\x0E-\x1F\x21\x23-\x5B\x5D-\x7F]|(?:\x5C[\x00-\x7F]))*\x22)))*@(?:(?:(?!.*[^.]{64,})(?:(?:(?:xn--)?[a-z0-9]+(?:-+[a-z0-9]+)*\.){1,126}){1,}(?:(?:[a-z][a-z0-9]*)|(?:(?:xn--)[a-z0-9]+))(?:-+[a-z0-9]+)*)|(?:\[(?:(?:IPv6:(?:(?:[a-f0-9]{1,4}(?::[a-f0-9]{1,4}){7})|(?:(?!(?:.*[a-f0-9][:\]]){7,})(?:[a-f0-9]{1,4}(?::[a-f0-9]{1,4}){0,5})?::(?:[a-f0-9]{1,4}(?::[a-f0-9]{1,4}){0,5})?)))|(?:(?:IPv6:(?:(?:[a-f0-9]{1,4}(?::[a-f0-9]{1,4}){5}:)|(?:(?!(?:.*[a-f0-9]:){5,})(?:[a-f0-9]{1,4}(?::[a-f0-9]{1,4}){0,3})?::(?:[a-f0-9]{1,4}(?::[a-f0-9]{1,4}){0,3}:)?)))?(?:(?:25[0-5])|(?:2[0-4][0-9])|(?:1[0-9]{2})|(?:[1-9]?[0-9]))(?:\.(?:(?:25[0-5])|(?:2[0-4][0-9])|(?:1[0-9]{2})|(?:[1-9]?[0-9]))){3}))\]))$/iD";

static EMAIL: LazyLock<std::result::Result<Pcre, String>> =
    LazyLock::new(|| Pcre::new(EMAIL_PATTERN.as_bytes()).map_err(|e| e.to_string()));

/// `false !== filter_var($value, \FILTER_VALIDATE_EMAIL)`.
///
/// The compat `filter_var()` does not port `FILTER_VALIDATE_EMAIL`, so this
/// does what PHP does: at most 320 bytes, and a match of PHP's pattern.
fn is_email(value: &str) -> Result<bool> {
    // The maximum length of an e-mail address is 320 octets, per RFC 2821.
    if value.len() > 320 {
        return Ok(false);
    }
    let regex = EMAIL
        .as_ref()
        .map_err(|e| Error::new(Class::Other(vec!["Error".to_owned()]), e.clone()))?;
    // a match error (the backtracking limit) is a failed validation
    Ok(regex.is_match(value.as_bytes()).unwrap_or(false))
}

/// `filter_var()` errors: a filter the PHP port does not reproduce.
fn filter(value: &str, filter: i64) -> Result<Value> {
    filter_var(&Value::from(value), filter, &Value::Null)
        .map_err(|e| Error::new(Class::Other(vec!["ValueError".to_owned()]), e.to_string()))
}

impl MailjetApiTransport {
    /// `new MailjetApiTransport($publicKey, $privateKey, $client,
    /// $dispatcher, $logger, $sandbox)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        public_key: impl Into<String>,
        private_key: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        sandbox: bool,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?.with_remote_templates(),
            public_key: public_key.into(),
            private_key: private_key.into(),
            sandbox,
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
        options.insert("headers", Value::Array(headers));
        options.insert(
            "auth_basic",
            Value::from(format!("{}:{}", self.public_key, self.private_key)),
        );
        options.insert("json", Value::Array(self.get_payload(email, envelope)?));
        let url = format!("https://{}/v{API_VERSION}/send", self.get_endpoint());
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
                    format!("Unable to send an email: \"{content}\" (code {status_code})."),
                    response,
                ));
            }
            Err(ResponseError::Transport(e)) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Mailjet server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        let status = get(get(at(&result, "Messages"), 0), "Status");
        if 200 != status_code
            || matches!(status, Value::String(status) if status.as_bytes() == b"error")
        {
            let error_message = get(
                get(get(get(at(&result, "Messages"), 0), "Errors"), 0),
                "ErrorMessage",
            );
            let error_details = if error_message.is_null() {
                content(&response)?
            } else {
                text(error_message)
            };

            return Err(Error::http_transport(
                format!("Unable to send an email: \"{error_details}\" (code {status_code})."),
                response,
            ));
        }

        // The response needs to contains a 'Messages' key that is an array
        if !matches!(at(&result, "Messages"), Value::Array(messages) if !messages.is_empty()) {
            return Err(Error::http_transport(
                format!(
                    "Unable to send an email: \"{}\" malformed api response.",
                    content(&response)?
                ),
                response,
            ));
        }

        let message_id = get(get(get(at(&result, "Messages"), 0), "To"), 0);
        sent_message.set_message_id(text(get(message_id, "MessageID")));

        Ok(response)
    }

    /// The fields of a remote template.
    fn add_template(message: &mut PhpArray, template: &RemoteTemplate) -> Result<()> {
        let reference = template.get_reference();
        if reference.is_empty() || !reference.bytes().all(|c| c.is_ascii_digit()) {
            return Err(Error::invalid_argument(format!(
                "The Mailjet API expects a numeric template id, \"{reference}\" given."
            )));
        }
        message.insert(
            "TemplateID",
            Value::from(ops::to_int(&Value::from(reference))),
        );
        message.insert("TemplateLanguage", Value::Bool(true));
        if !template.get_variables().is_empty() {
            message.insert("Variables", Value::Array(template.get_variables().clone()));
        }
        Ok(())
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, there is more than one Reply-To
    /// address, a header cannot be rendered, or a JSON header does not
    /// decode (`JsonException`).
    pub fn get_payload(&self, email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let html = html_body(email);
        let (attachments, inlines) = Self::prepare_attachments(email)?;

        let template = email.get_remote_template();
        let sender = envelope.lock().get_sender()?;
        let mut message = PhpArray::new();
        message.insert("From", Self::format_address(&sender));
        message.insert(
            "To",
            Self::format_addresses(&AbstractApiTransport::get_recipients(email, envelope)),
        );
        if template.is_none() || email.get_subject().is_some() {
            message.insert("Subject", email.get_subject().map_or(Value::Null, string));
        }
        message.insert("Attachments", Value::Array(attachments));
        message.insert("InlinedAttachments", Value::Array(inlines));
        let emails = email.get_cc();
        if !emails.is_empty() {
            message.insert("Cc", Self::format_addresses(&emails));
        }
        let emails = email.get_bcc();
        if !emails.is_empty() {
            message.insert("Bcc", Self::format_addresses(&emails));
        }
        let emails = email.get_reply_to();
        if let Some(reply_to) = emails.first() {
            if 1 < emails.len() {
                return Err(Error::transport(format!(
                    "Mailjet's API only supports one Reply-To email, {} given.",
                    emails.len()
                )));
            }
            message.insert("ReplyTo", Self::format_address(reply_to));
        }
        if let Some(text) = text_body(email) {
            message.insert("TextPart", string(text));
        }
        if let Some(html) = html {
            message.insert("HTMLPart", string(html));
        }

        // resolve the generic header first, so a native x-mailjet-track* header always wins regardless of iteration order
        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            for (field, flag) in [
                ("TrackOpens", tracking.get_opens()),
                ("TrackClicks", tracking.get_clicks()),
            ] {
                if let Some(flag) = flag {
                    message.insert(
                        field,
                        Value::from(if flag { "enabled" } else { "disabled" }),
                    );
                }
            }
        }

        let mut custom_headers = PhpArray::new();
        for (header_name, header) in email.get_headers().all() {
            if let Some((_, field, cast)) = HEADER_TO_MESSAGE
                .iter()
                .find(|(name, _, _)| *name == header_name)
            {
                if "x-mj-templateid" == header_name {
                    trigger_deprecation(
                        b"symfony/mailjet-mailer",
                        b"8.2",
                        format!(
                            "Using the \"X-MJ-TemplateID\" email header to select a Mailjet template is deprecated, use a \"{}\" instead.",
                            RemoteTemplateEmail::CLASS
                        )
.as_bytes(),
                    );
                }
                let body = String::from_utf8_lossy(&header.get_body_as_string()?).into_owned();
                message.insert(*field, Self::cast_custom_header(&body, *cast)?);
                continue;
            }

            if header_name.eq_ignore_ascii_case(TrackingHeader::NAME) {
                continue;
            }

            if FORBIDDEN_HEADERS.contains(&header_name) {
                continue;
            }

            if custom_headers.is_empty() {
                // $message['Headers'] takes its place where the first one is set
                message.insert("Headers", Value::Null);
            }
            custom_headers.insert(header.get_name(), string(header.get_body_as_string()?));
        }
        if !custom_headers.is_empty() {
            message.insert("Headers", Value::Array(custom_headers));
        }

        if let Some(template) = template {
            Self::add_template(&mut message, template)?;
        }

        let mut payload = PhpArray::new();
        payload.insert(
            "Messages",
            Value::Array(PhpArray::list([Value::Array(message)])),
        );
        payload.insert("SandBoxMode", Value::Bool(self.sandbox));

        Ok(payload)
    }

    /// `formatAddresses($addresses)`.
    fn format_addresses(addresses: &[Address]) -> Value {
        Value::Array(PhpArray::list(addresses.iter().map(Self::format_address)))
    }

    /// `formatAddress($address)`.
    fn format_address(address: &Address) -> Value {
        let mut formatted = PhpArray::new();
        formatted.insert("Email", string(address.get_address()));
        formatted.insert("Name", string(address.get_name()));
        Value::Array(formatted)
    }

    /// `prepareAttachments($email, $html)`: the attachments and the inline
    /// ones (`$html` is returned as it is given).
    fn prepare_attachments(email: &Email) -> Result<(PhpArray, PhpArray)> {
        let mut attachments = Vec::new();
        let mut inlines = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let filename = attachment_filename(&attachment)?;
            let mut formatted = PhpArray::new();
            formatted.insert(
                "ContentType",
                Value::from(format!(
                    "{}/{}",
                    attachment.get_media_type(),
                    attachment.get_media_subtype()
                )),
            );
            formatted.insert("Filename", filename.clone().map_or(Value::Null, string));
            formatted.insert("Base64Content", string(attachment.body_to_string()?));
            let inline = matches!(
                headers.get_header_body("Content-Disposition"),
                Some(HeaderBody::Text(disposition)) if disposition == b"inline"
            );
            if inline {
                let content_id = if attachment.has_content_id() {
                    Value::from(attachment.get_content_id()?)
                } else {
                    filename.map_or(Value::Null, string)
                };
                formatted.insert("ContentID", content_id);
                inlines.push(Value::Array(formatted));
            } else {
                attachments.push(Value::Array(formatted));
            }
        }

        Ok((PhpArray::list(attachments), PhpArray::list(inlines)))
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

    /// `castCustomHeader($value, $type)`.
    fn cast_custom_header(value: &str, cast: Cast) -> Result<Value> {
        Ok(match cast {
            Cast::Bool => filter(value, FILTER_VALIDATE_BOOL)?,
            Cast::Int => Value::from(ops::to_int(&Value::from(value))),
            Cast::Json => json::decode_assoc(value.as_bytes(), 512, false).map_err(|e| {
                Error::new(Class::Other(vec!["JsonException".to_owned()]), e.message())
            })?,
            Cast::String => Value::from(value),

            // The API transport supports a richer address format than the SMTP relay. Use a special case to support both with BC.
            Cast::TemplateErrorReporting => {
                if is_email(value)? {
                    let mut address = PhpArray::new();
                    address.insert("Email", Value::from(value));
                    address.insert("Name", Value::from(""));
                    Value::Array(address)
                } else {
                    Self::cast_custom_header(value, Cast::Json)?
                }
            }
        })
    }
}

/// `$response->getContent(false)`.
fn content(response: &Response) -> Result<String> {
    let content = response
        .get_content(false)
        .map_err(|e| Error::from_throwable(Box::new(e)))?;
    Ok(String::from_utf8_lossy(&content).into_owned())
}

/// `assertEquals()` of two transports.
impl PartialEq for MailjetApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.public_key == other.public_key
            && self.private_key == other.private_key
            && self.sandbox == other.sandbox
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MailjetApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "mailjet+api://{}{}",
            self.get_endpoint(),
            if self.sandbox { "?sandbox=true" } else { "" }
        )
    }
}

impl TransportInterface for MailjetApiTransport {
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

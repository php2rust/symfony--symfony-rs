//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\Transport\MicrosoftGraphApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-graph-mailer Transport/MicrosoftGraphApiTransport.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64, url};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    attachment_content_type, html_body, inline_content_id, string,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::email::{PRIORITY_HIGH, PRIORITY_HIGHEST, PRIORITY_LOW, PRIORITY_LOWEST};
use symfony_mime::header::HeaderBody;
use symfony_mime::{Address, Email};

use crate::token_manager::{SharedTokenManager, TokenManager};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MicrosoftGraph\\Transport\\MicrosoftGraphApiTransport";

/// The `x-` headers that belong to the API request rather than to the
/// message.
const HEADERS_TO_BYPASS: [&str; 2] = ["x-ms-client-request-id", "x-ms-content-sha256"];

/// `class MicrosoftGraphApiTransport extends AbstractApiTransport`.
pub struct MicrosoftGraphApiTransport {
    api: AbstractApiTransport,
    graph_endpoint: String,
    token_manager: SharedTokenManager,
    no_save: bool,
}

impl fmt::Debug for MicrosoftGraphApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MicrosoftGraphApiTransport")
            .field("graph_endpoint", &self.graph_endpoint)
            .field("token_manager", &self.token_manager)
            .field("no_save", &self.no_save)
            .finish_non_exhaustive()
    }
}

/// `getEmailAddress($address)`.
fn get_email_address(address: &Address) -> Value {
    let mut data = PhpArray::new();
    data.insert("address", string(address.get_address()));
    if !address.get_name().is_empty() {
        data.insert("name", string(address.get_name()));
    }

    let mut email_address = PhpArray::new();
    email_address.insert("emailAddress", Value::Array(data));
    Value::Array(email_address)
}

/// `array_map($this->getEmailAddress(...), $addresses)`.
fn get_email_addresses(addresses: &[Address]) -> PhpArray {
    PhpArray::list(addresses.iter().map(get_email_address))
}

impl MicrosoftGraphApiTransport {
    /// `new MicrosoftGraphApiTransport($graphEndpoint, $tokenManager,
    /// $noSave, $client, $dispatcher, $logger)`: `$graphEndpoint` is the
    /// Graph API URL to which to POST emails, `$noSave` whether to skip
    /// saving the sent message in the Sent Items box.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        graph_endpoint: impl Into<String>,
        token_manager: SharedTokenManager,
        no_save: bool,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            graph_endpoint: graph_endpoint.into(),
            token_manager,
            no_save,
        })
    }

    fn do_send_api(&self, email: &Email, envelope: &EnvelopeRef) -> Result<Response> {
        let sender = envelope.lock().get_sender()?;
        // str_replace('%40', '@', rawurlencode($address))
        let user =
            String::from_utf8_lossy(&url::rawurlencode(sender.get_address())).replace("%40", "@");
        let endpoint = format!("https://{}/v1.0/users/{user}/sendMail", self.graph_endpoint);
        let payload = self.get_payload(email, envelope)?;
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(payload));
        options.insert("auth_bearer", Value::from(self.token_manager.get_token()?));
        let response = self
            .api
            .http
            .client()
            .request("POST", endpoint.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Microsoft server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 202 != status_code {
            let content = response
                .get_content(false)
                .map_or_else(|_| String::new(), |c| c.to_string_lossy().into_owned());
            return Err(Error::http_transport(
                format!("Unable to send an email: {content} (code {status_code})."),
                response,
            ));
        }

        Ok(response)
    }

    /// `getPayload($email, $envelope)`.
    fn get_payload(&self, email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let mut message = PhpArray::new();
        message.insert("sender", get_email_address(&sender));
        message.insert("subject", email.get_subject().map_or(Value::Null, string));
        message.insert("body", Value::Array(Self::get_body_payload(email)));
        message.insert("importance", Value::from(Self::get_importance_level(email)));
        message.insert(
            "toRecipients",
            Value::Array(get_email_addresses(&AbstractApiTransport::get_recipients(
                email, envelope,
            ))),
        );

        // Microsoft only supports a single from
        if let Some(from) = email.get_from().first() {
            message.insert("from", get_email_address(from));
        }

        let attachments = Self::get_message_attachments(email)?;
        if !attachments.is_empty() {
            message.insert("attachments", Value::Array(attachments));
        }

        let bcc = get_email_addresses(&email.get_bcc());
        if !bcc.is_empty() {
            message.insert("bccRecipients", Value::Array(bcc));
        }

        let cc = get_email_addresses(&email.get_cc());
        if !cc.is_empty() {
            message.insert("ccRecipients", Value::Array(cc));
        }

        let headers = Self::get_message_custom_headers(email)?;
        if !headers.is_empty() {
            message.insert("internetMessageHeaders", Value::Array(headers));
        }

        let reply_to = get_email_addresses(&email.get_reply_to());
        if !reply_to.is_empty() {
            message.insert("replyTo", Value::Array(reply_to));
        }

        let mut data = PhpArray::new();
        data.insert("message", Value::Array(message));
        if self.no_save {
            data.insert("saveToSentItems", Value::Bool(false));
        }

        Ok(data)
    }

    /// `getBodyPayload($email)`: Microsoft message can either be HTML or
    /// text, but not both.
    fn get_body_payload(email: &Email) -> PhpArray {
        let mut body = PhpArray::new();
        if let Some(html) = html_body(email) {
            body.insert("content", string(html));
            body.insert("contentType", Value::from("html"));
            return body;
        }

        body.insert(
            "content",
            email
                .get_text_body()
                .and_then(AbstractApiTransport::body_string)
                .map_or(Value::Null, string),
        );
        body.insert("contentType", Value::from("text"));
        body
    }

    /// `getMessageAttachments($email)`.
    fn get_message_attachments(email: &Email) -> Result<PhpArray> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let filename = headers.get_header_parameter("Content-Disposition", "filename")?;
            let disposition = match headers.get_header_body("Content-Disposition") {
                Some(HeaderBody::Text(disposition)) => Some(disposition),
                _ => None,
            };

            let mut attr = PhpArray::new();
            attr.insert(
                "@odata.type",
                Value::from("#microsoft.graph.fileAttachment"),
            );
            attr.insert("name", filename.map_or(Value::Null, string));
            attr.insert(
                "contentBytes",
                Value::from(base64::encode(&attachment.get_body()?)),
            );
            attr.insert(
                "contentType",
                Value::from(attachment_content_type(&attachment)),
            );

            if disposition.as_deref() == Some(b"inline".as_slice()) {
                attr.insert("contentId", string(inline_content_id(&attachment)?));
                attr.insert("isInline", Value::Bool(true));
            }

            attachments.push(Value::Array(attr));
        }

        Ok(PhpArray::list(attachments))
    }

    /// `getMessageCustomHeaders($email)`: Graph rejects the whole request
    /// when an `internetMessageHeaders` name does not start with "x-", so
    /// forwarding anything else fails the send instead of dropping a
    /// header.
    fn get_message_custom_headers(email: &Email) -> Result<PhpArray> {
        let mut headers = Vec::new();
        for (name, header) in email.get_headers().all() {
            if !name.starts_with("x-") || HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            let mut entry = PhpArray::new();
            entry.insert("name", Value::from(header.get_name()));
            entry.insert("value", string(header.get_body_as_string()?));
            headers.push(Value::Array(entry));
        }

        Ok(PhpArray::list(headers))
    }

    /// `getImportanceLevel($email)`.
    fn get_importance_level(email: &Email) -> &'static str {
        match email.get_priority() {
            PRIORITY_HIGHEST | PRIORITY_HIGH => "high",
            PRIORITY_LOW | PRIORITY_LOWEST => "low",
            _ => "normal",
        }
    }
}

/// `assertEquals()` of two transports: the endpoint, the `noSave` flag and
/// the token managers' settings.
impl PartialEq for MicrosoftGraphApiTransport {
    fn eq(&self, other: &Self) -> bool {
        let managers = match (
            (&*self.token_manager as &dyn Any).downcast_ref::<TokenManager>(),
            (&*other.token_manager as &dyn Any).downcast_ref::<TokenManager>(),
        ) {
            (Some(a), Some(b)) => a == b,
            _ => Arc::ptr_eq(&self.token_manager, &other.token_manager),
        };
        self.graph_endpoint == other.graph_endpoint && self.no_save == other.no_save && managers
    }
}

impl fmt::Display for MicrosoftGraphApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "microsoftgraph+api://{}", self.graph_endpoint)
    }
}

impl TransportInterface for MicrosoftGraphApiTransport {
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

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.api.http.base)
    }
}

//! Port of Symfony\Component\Mailer\Bridge\Cloudflare\Transport\CloudflareApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cloudflare-mailer Transport/CloudflareApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    at, attachment_base64, endpoint, get, raw_content, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, AbstractTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::Headers;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Cloudflare\\Transport\\CloudflareApiTransport";

const HOST: &str = "api.cloudflare.com";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `final class CloudflareApiTransport extends AbstractApiTransport`.
pub struct CloudflareApiTransport {
    api: AbstractApiTransport,
    account_id: String,
    api_token: String,
}

impl fmt::Debug for CloudflareApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $apiToken
        f.debug_struct("CloudflareApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl CloudflareApiTransport {
    /// `new CloudflareApiTransport($accountId, $apiToken, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        account_id: impl Into<String>,
        api_token: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            account_id: account_id.into(),
            api_token: api_token.into(),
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
        headers.insert(
            "Authorization",
            Value::from(format!("Bearer {}", self.api_token)),
        );
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!(
            "https://{}/client/v4/accounts/{}/email/sending/send",
            self.get_endpoint(),
            self.account_id
        );
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        let _ = sent_message;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Cloudflare server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            return match response.to_array(false) {
                Ok(result) => {
                    let messages: Vec<String> = match at(&result, "errors") {
                        Value::Array(errors) => errors
                            .values()
                            .map(|error| get(error, "message"))
                            .filter(|message| !message.is_null())
                            .map(text)
                            .collect(),
                        _ => Vec::new(),
                    };
                    Err(Error::http_transport(
                        format!(
                            "Unable to send an email: {} (code: {status_code})",
                            messages.join("; ")
                        ),
                        response,
                    ))
                }
                Err(e) if e.is_a(DECODING) => {
                    let content = raw_content(&response)?;
                    Err(Error::http_transport(
                        format!("Unable to send an email: {content} (code: {status_code})"),
                        response,
                    )
                    .with_previous(Arc::new(e)))
                }
                Err(e) => Err(Error::from_throwable(Box::new(e))),
            };
        }

        Ok(response)
    }

    /// `getPayload($email, $envelope)`.
    fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let recipients = AbstractApiTransport::get_recipients(email, envelope);
        let mut payload = PhpArray::new();
        payload.insert("from", Self::format_address(&sender));
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        payload.insert("to", Self::format_addresses(&recipients));

        let headers = Self::prepare_headers(email.get_headers())?;
        if !headers.is_empty() {
            payload.insert("headers", Value::Array(headers));
        }
        for (key, addresses) in [("cc", email.get_cc()), ("bcc", email.get_bcc())] {
            if !addresses.is_empty() {
                payload.insert(key, Self::format_addresses(&addresses));
            }
        }
        if let Some(reply_to) = email.get_reply_to().first() {
            payload.insert("reply_to", Self::format_address(reply_to));
        }
        for (key, body) in [
            ("html", email.get_html_body()),
            ("text", email.get_text_body()),
        ] {
            if let Some(Body::String(body)) = body {
                payload.insert(key, string(body.clone()));
            }
        }
        let attachments = email
            .get_attachments()
            .iter()
            .map(Self::format_attachment)
            .collect::<Result<Vec<_>>>()?;
        if !attachments.is_empty() {
            payload.insert("attachments", Value::Array(PhpArray::list(attachments)));
        }

        Ok(payload)
    }

    fn format_addresses(addresses: &[Address]) -> Value {
        Value::Array(PhpArray::list(addresses.iter().map(Self::format_address)))
    }

    /// `formatAddress($address)`.
    fn format_address(address: &Address) -> Value {
        let mut formatted = PhpArray::new();
        formatted.insert("address", string(address.get_address()));
        formatted.insert("name", string(address.get_name()));
        Value::Array(formatted)
    }

    /// `formatAttachment($attachment)`.
    fn format_attachment(attachment: &DataPart) -> Result<Value> {
        let disposition = attachment.get_disposition();
        let mut part = PhpArray::new();
        part.insert("content", attachment_base64(attachment)?);
        part.insert("disposition", disposition.map_or(Value::Null, Value::from));
        part.insert(
            "filename",
            attachment.get_filename().map_or(Value::Null, string),
        );
        part.insert("type", Value::from(attachment.get_content_type()));
        if disposition == Some("inline") {
            part.insert("content_id", Value::from(attachment.get_content_id()?));
        }
        Ok(Value::Array(part))
    }

    /// `prepareHeaders($headers)`: the names are compared as they are
    /// written.
    fn prepare_headers(headers: &Headers) -> Result<PhpArray> {
        let mut prepared = PhpArray::new();
        for (_, header) in headers.all() {
            if !["From", "Subject", "To", "Bcc", "Cc", "Reply-To"].contains(&header.get_name()) {
                prepared.insert(header.get_name(), string(header.get_body_as_string()?));
            }
        }
        Ok(prepared)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(&self.api.http, HOST)
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for CloudflareApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.account_id == other.account_id
            && self.api_token == other.api_token
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for CloudflareApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cloudflare+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for CloudflareApiTransport {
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

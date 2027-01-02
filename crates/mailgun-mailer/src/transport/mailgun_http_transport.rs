//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Transport\MailgunHttpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailgun-mailer Transport/MailgunHttpTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, url};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::{AbstractHttpTransport, SharedHttpClient};
use symfony_mailer::transport::abstract_transport::stringify_addresses;
use symfony_mailer::transport::api_support::{
    ResponseError, at, message_or_content, status_and_array, string, text,
};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart};

use super::mailgun_api_transport::endpoint;
use super::{add_mailgun_headers, add_tracking_headers};

/// `MailgunHttpTransport::class`.
const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Transport\\MailgunHttpTransport";

/// `class MailgunHttpTransport extends AbstractHttpTransport`.
pub struct MailgunHttpTransport {
    http: AbstractHttpTransport,
    key: String,
    domain: String,
    region: Option<String>,
}

impl fmt::Debug for MailgunHttpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("MailgunHttpTransport")
            .field("endpoint", &self.get_endpoint())
            .field("domain", &self.domain)
            .finish_non_exhaustive()
    }
}

impl MailgunHttpTransport {
    /// `new MailgunHttpTransport($key, $domain, $region, $client,
    /// $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        key: impl Into<String>,
        domain: impl Into<String>,
        region: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            http: AbstractHttpTransport::new(client, dispatcher, logger)?
                .with_class(CLASS)
                .with_tracking_headers(add_tracking_headers),
            key: key.into(),
            domain: domain.into(),
            region: region.map(ToOwned::to_owned),
        })
    }

    /// `setHost($host)`.
    #[must_use]
    pub fn set_host(self, host: Option<&str>) -> Self {
        self.http.set_host(host);
        self
    }

    /// `setPort($port)`.
    #[must_use]
    pub fn set_port(self, port: Option<i64>) -> Self {
        self.http.set_port(port);
        self
    }

    /// `doSendHttp($message)`.
    fn do_send_http(&self, message: &mut SentMessage) -> Result<Response> {
        let recipients = message.get_envelope().lock().get_recipients();
        let mime = DataPart::new(message.to_string()?, Some(b"message.mime"), None, None)?;
        let body = MultipartPart::form_data([
            (
                FormKey::from("to"),
                FormValue::String(stringify_addresses(&recipients)?.join(&b","[..])),
            ),
            (FormKey::from("message"), FormValue::from(mime)),
        ]);
        let mut headers = Vec::new();
        for (_, header) in body.get_prepared_headers()?.all() {
            headers.push(string(header.to_string()?));
        }

        let endpoint = format!(
            "{}/v3/{}/messages.mime",
            self.get_endpoint(),
            String::from_utf8_lossy(&url::urlencode(self.domain.as_bytes()))
        );
        let mut options = PhpArray::new();
        options.insert("http_version", Value::from("1.1"));
        options.insert("auth_basic", Value::from(format!("api:{}", self.key)));
        options.insert("headers", Value::Array(PhpArray::list(headers)));
        // $body->bodyToIterable(), read whole
        options.insert("body", string(body.body_to_iterable()?.concat()));
        let response = self
            .http
            .client()
            .request("POST", format!("https://{endpoint}").as_bytes(), options)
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
                    "Could not reach the remote Mailgun server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let message = message_or_content(at(&result, "message"), &response)?;
            return Err(Error::http_transport(
                format!("Unable to send an email: {message} (code {status_code})."),
                response,
            ));
        }

        message.set_message_id(text(at(&result, "id")));

        Ok(response)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(self.http.host(), self.http.port(), self.region.as_deref())
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for MailgunHttpTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.domain == other.domain
            && self.region == other.region
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MailgunHttpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "mailgun+https://{}?domain={}",
            self.get_endpoint(),
            self.domain
        )
    }
}

impl TransportInterface for MailgunHttpTransport {
    /// `MailgunHeadersTrait::send()`: a `Message` is cloned and gets the
    /// Mailgun headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        let message = if message.is_message() {
            let message = message.clone_message();
            message.with_headers_mut(add_mailgun_headers).transpose()?;
            message
        } else {
            message.clone()
        };

        self.http
            .send(&self.to_string(), &message, envelope, |sent| {
                self.do_send_http(sent)
            })
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.http.base)
    }
}

//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Transport\MandrillHttpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailchimp-mailer Transport/MandrillHttpTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::{AbstractHttpTransport, SharedHttpClient};
use symfony_mailer::transport::api_support::{ResponseError, get, status_and_array, string, text};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};

use super::mandrill_api_transport::{endpoint, error_response};
use super::{add_mandrill_headers, add_tracking_headers};

/// `MandrillHttpTransport::class`.
const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Transport\\MandrillHttpTransport";

/// `class MandrillHttpTransport extends AbstractHttpTransport`.
pub struct MandrillHttpTransport {
    http: AbstractHttpTransport,
    key: String,
}

impl fmt::Debug for MandrillHttpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("MandrillHttpTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl MandrillHttpTransport {
    /// `new MandrillHttpTransport($key, $client, $dispatcher, $logger)`.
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
            http: AbstractHttpTransport::new(client, dispatcher, logger)?
                .with_class(CLASS)
                .with_tracking_headers(add_tracking_headers),
            key: key.into(),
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

    fn do_send_http(&self, message: &mut SentMessage) -> Result<Response> {
        let (sender, recipients) = {
            let envelope = message.get_envelope();
            let envelope = envelope.lock();
            (envelope.get_sender()?, envelope.get_recipients())
        };
        let to: Vec<Value> = recipients
            .iter()
            .map(|recipient| string(recipient.get_address()))
            .collect();
        let mut json = PhpArray::new();
        json.insert("key", Value::from(self.key.as_str()));
        json.insert("to", Value::Array(PhpArray::list(to)));
        json.insert("from_email", string(sender.get_address()));
        json.insert("from_name", string(sender.get_name()));
        json.insert("raw_message", string(message.to_string()?));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(json));
        let url = format!(
            "https://{}/api/1.0/messages/send-raw.json",
            self.get_endpoint()
        );
        let response = self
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

        // $result[0]['_id']
        let first = result.get(&Key::Int(0)).unwrap_or(&Value::Null);
        message.set_message_id(text(get(first, "_id")));

        Ok(response)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(self.http.host(), self.http.port())
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for MandrillHttpTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MandrillHttpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mandrill+https://{}", self.get_endpoint())
    }
}

impl TransportInterface for MandrillHttpTransport {
    /// `MandrillHeadersTrait::send()`: a `Message` is cloned and gets the
    /// Mandrill headers first.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        let message = if message.is_message() {
            let message = message.clone_message();
            message.with_headers_mut(add_mandrill_headers).transpose()?;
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

//! Port of Symfony\Component\Mailer\Transport\AbstractHttpTransport.php:
//! the base of the transports that send over HTTP.
//!
//! A subclass holds an [`AbstractHttpTransport`] and sends with
//! [`AbstractHttpTransport::send`], whose closure is its `doSendHttp()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/AbstractHttpTransport.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::{HttpClient, HttpClientInterface, Response};

use crate::exception::{Class, Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_transport::{AbstractTransport, TrackingHeaders};

/// The `TransportExceptionInterface` of the HTTP client contracts.
const HTTP_CLIENT_TRANSPORT_EXCEPTION: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// A `HttpClientInterface` object.
pub type SharedHttpClient = Arc<dyn HttpClientInterface>;

/// `abstract class AbstractHttpTransport extends AbstractTransport`.
pub struct AbstractHttpTransport {
    /// The `AbstractTransport` part.
    pub base: AbstractTransport,
    client: SharedHttpClient,
    host: Mutex<Option<String>>,
    port: Mutex<Option<i64>>,
}

impl AbstractHttpTransport {
    /// `parent::__construct($client, $dispatcher, $logger)`: without a
    /// client, `HttpClient::create()`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        let client = match client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50).map_err(|error| {
                Error::new(
                    Class::Other(vec![error.class()]),
                    error.message().to_string_lossy(),
                )
            })?),
        };
        Ok(Self {
            base: AbstractTransport::new(dispatcher, logger),
            client,
            host: Mutex::new(None),
            port: Mutex::new(None),
        })
    }

    /// The transport of the class `class` (see
    /// [`AbstractTransport::with_class`]).
    #[must_use]
    pub fn with_class(mut self, class: &'static str) -> Self {
        self.base = self.base.with_class(class);
        self
    }

    /// The transport of a class that overrides `addTrackingHeaders()`.
    #[must_use]
    pub fn with_tracking_headers(mut self, tracking_headers: TrackingHeaders) -> Self {
        self.base = self.base.with_tracking_headers(tracking_headers);
        self
    }

    /// The transport of a class that implements
    /// `RemoteTemplateTransportInterface`.
    #[must_use]
    pub fn with_remote_templates(mut self) -> Self {
        self.base = self.base.with_remote_templates();
        self
    }

    /// `$this->client`.
    pub fn client(&self) -> &SharedHttpClient {
        &self.client
    }

    /// `setHost($host)`.
    pub fn set_host(&self, host: Option<&str>) -> &Self {
        *self.host.lock().unwrap_or_else(PoisonError::into_inner) = host.map(str::to_owned);
        self
    }

    /// `$this->host`.
    pub fn host(&self) -> Option<String> {
        self.host
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `setPort($port)`.
    pub fn set_port(&self, port: Option<i64>) -> &Self {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner) = port;
        self
    }

    /// `$this->port`.
    pub fn port(&self) -> Option<i64> {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `send($message, $envelope)` of the transport `name`, whose
    /// `doSendHttp()` is `do_send_http`.
    ///
    /// # Errors
    ///
    /// What `AbstractTransport::send()` and `doSendHttp()` throw.
    pub fn send(
        &self,
        name: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        do_send_http: impl FnOnce(&mut SentMessage) -> Result<Response>,
    ) -> Result<Option<SentMessage>> {
        self.base.send(name, message, envelope, |sent_message| {
            Self::do_send(sent_message, do_send_http)
        })
    }

    /// The same of the class `class` (`static::class`).
    ///
    /// # Errors
    ///
    /// The same.
    pub fn send_as(
        &self,
        name: &str,
        class: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        do_send_http: impl FnOnce(&mut SentMessage) -> Result<Response>,
    ) -> Result<Option<SentMessage>> {
        self.base
            .send_as(name, class, message, envelope, |sent_message| {
                Self::do_send(sent_message, do_send_http)
            })
    }

    /// `doSend($message)`: the debug information of the response is added
    /// to the message, or to the `HttpTransportException`. An exception of
    /// the HTTP client about the connection becomes a `TransportException`,
    /// so that a failover transport uses its next transport.
    ///
    /// # Errors
    ///
    /// What `doSendHttp()` throws.
    pub fn do_send(
        message: &mut SentMessage,
        do_send_http: impl FnOnce(&mut SentMessage) -> Result<Response>,
    ) -> Result<()> {
        match do_send_http(message) {
            Ok(response) => {
                message.append_debug(&debug_info(&response));
                Ok(())
            }
            Err(mut error)
                if error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException") =>
            {
                let debug = error.get_response().map_or_else(String::new, debug_info);
                error.append_debug(&debug);
                Err(error)
            }
            Err(error) if error.is_a(HTTP_CLIENT_TRANSPORT_EXCEPTION) => {
                Err(Error::transport(error.message().to_owned()).with_previous(Arc::new(error)))
            }
            Err(error) => Err(error),
        }
    }
}

/// `$response->getInfo('debug') ?? ''`.
fn debug_info(response: &Response) -> String {
    match response.get_info(Some("debug")) {
        Value::Null => String::new(),
        value => value
            .to_php_string()
            .map_or_default(|text| text.to_string_lossy().into_owned()),
    }
}

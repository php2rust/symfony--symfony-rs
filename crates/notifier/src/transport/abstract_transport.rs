//! Port of symfony/notifier Transport/AbstractTransport.php.
//!
//! A transport built on it holds an [`AbstractTransport`] and gives its
//! `doSend()` to [`AbstractTransport::send`]. The HTTP client upstream
//! keeps for the bridges is not held: no bridge is ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/AbstractTransport.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};

use crate::event::{FailedMessageEvent, MessageEvent, SentMessageEvent};
use crate::message::{SentMessage, SharedMessage};
use crate::{Error, Result};

/// `AbstractTransport::HOST`.
pub const HOST: &str = "localhost";

/// The state of `abstract class AbstractTransport`.
pub struct AbstractTransport {
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    endpoint: Mutex<(Option<String>, Option<i64>)>,
}

impl std::fmt::Debug for AbstractTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractTransport")
            .field("dispatcher", &self.dispatcher.is_some())
            .field("endpoint", &self.endpoint)
            .finish()
    }
}

fn dispatch(
    dispatcher: &Arc<dyn EventDispatcherInterface>,
    event: &mut dyn EventObject,
) -> Result<()> {
    dispatcher
        .dispatch(event, None)
        .map_err(Error::from_throwable)
}

/// A shared HTTP client (`HttpClientInterface`).
#[cfg(feature = "http-client")]
pub type SharedHttpClient = Arc<dyn symfony_http_client::HttpClientInterface>;

/// The `$client` of `AbstractTransport::__construct($client, ...)`:
/// without a client, `HttpClient::create()`.
///
/// # Errors
///
/// What `HttpClient::create()` throws.
#[cfg(feature = "http-client")]
pub fn http_client(client: Option<SharedHttpClient>) -> Result<SharedHttpClient> {
    match client {
        Some(client) => Ok(client),
        None => Ok(Arc::new(
            symfony_http_client::HttpClient::create(php_value::PhpArray::new(), 6, 50)
                .map_err(|error| Error::from_throwable(Box::new(error)))?,
        )),
    }
}

/// A transport that extends `AbstractTransport`: `setHost()` and
/// `setPort()` (the bridges' tests set them).
pub trait ConfigurableTransport: super::TransportInterface {
    /// The `AbstractTransport` part.
    fn abstract_transport(&self) -> &AbstractTransport;

    /// `setHost($host)`.
    fn set_host(&self, host: Option<&str>) -> &Self
    where
        Self: Sized,
    {
        self.abstract_transport().set_host(host);
        self
    }

    /// `setPort($port)`.
    fn set_port(&self, port: Option<i64>) -> &Self
    where
        Self: Sized,
    {
        self.abstract_transport().set_port(port);
        self
    }
}

impl AbstractTransport {
    /// `__construct($client, $dispatcher)`.
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Self {
        Self {
            dispatcher,
            endpoint: Mutex::new((None, None)),
        }
    }

    /// `setHost($host)`.
    pub fn set_host(&self, host: Option<&str>) -> &Self {
        self.endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0 = host.map(str::to_owned);
        self
    }

    /// `setPort($port)`.
    pub fn set_port(&self, port: Option<i64>) -> &Self {
        self.endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1 = port;
        self
    }

    /// `getEndpoint()`, with `getDefaultHost()` = `default_host`.
    pub fn endpoint(&self, default_host: &str) -> String {
        let (host, port) = self
            .endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let host = host
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| default_host.to_owned());
        match port.filter(|p| *p != 0) {
            Some(port) => format!("{host}:{port}"),
            None => host,
        }
    }

    /// `send($message)`, whose `doSend()` is `do_send`.
    ///
    /// # Errors
    ///
    /// What a listener or `doSend()` throws.
    pub fn send(
        &self,
        message: &SharedMessage,
        do_send: impl FnOnce(&SharedMessage) -> Result<SentMessage>,
    ) -> Result<SentMessage> {
        let Some(dispatcher) = &self.dispatcher else {
            return do_send(message);
        };
        dispatch(dispatcher, &mut MessageEvent::new(message.clone(), false))?;
        let sent = match do_send(message) {
            Ok(sent) => sent,
            Err(error) => {
                dispatch(
                    dispatcher,
                    &mut FailedMessageEvent::new(message.clone(), error.clone()),
                )?;
                return Err(error);
            }
        };
        dispatch(dispatcher, &mut SentMessageEvent::new(sent.clone()))?;
        Ok(sent)
    }
}

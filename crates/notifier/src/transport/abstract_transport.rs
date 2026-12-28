//! Port of symfony/notifier Transport/AbstractTransport.php.
//!
//! A transport built on it holds an [`AbstractTransport`] and gives its
//! `doSend()` to [`AbstractTransport::send`]. A bridge's transport holds
//! the HTTP client itself (`http_client()`, feature `http-client`), and
//! [`abstract_transport!`](crate::abstract_transport) writes its
//! `TransportInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/AbstractTransport.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};

use crate::event::{FailedMessageEvent, MessageEvent, SentMessageEvent};
use crate::message::{MessageInterface, SentMessage, SharedMessage};
use crate::{Error, Result};

/// `AbstractTransport::HOST`.
pub const HOST: &str = "localhost";

/// The state of `abstract class AbstractTransport`.
pub struct AbstractTransport {
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    endpoint: Mutex<(Option<String>, Option<i64>)>,
    /// `$this->ssl`.
    ssl: Mutex<Option<bool>>,
    /// `static::SSL`.
    default_ssl: bool,
}

impl std::fmt::Debug for AbstractTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractTransport")
            .field("dispatcher", &self.dispatcher.is_some())
            .field("endpoint", &self.endpoint)
            .field("http_scheme", &self.http_scheme())
            .finish_non_exhaustive()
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
            symfony_http_client::HttpClient::create(
                php2rs_compatibility_tools::value::PhpArray::new(),
                6,
                50,
            )
            .map_err(|error| Error::from_throwable(Box::new(error)))?,
        )),
    }
}

/// A transport that extends `AbstractTransport`: `setHost()`, `setPort()`
/// and `setSsl()` (the bridges' tests set them).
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

    /// `setSsl($ssl)`.
    fn set_ssl(&self, ssl: Option<bool>) -> &Self
    where
        Self: Sized,
    {
        self.abstract_transport().set_ssl(ssl);
        self
    }
}

impl AbstractTransport {
    /// `__construct($client, $dispatcher)`.
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Self {
        Self {
            dispatcher,
            endpoint: Mutex::new((None, None)),
            ssl: Mutex::new(None),
            default_ssl: true,
        }
    }

    /// `const SSL = false`: a transport that uses plain HTTP by default.
    #[must_use]
    pub fn without_ssl(mut self) -> Self {
        self.default_ssl = false;
        self
    }

    /// `setSsl($ssl)`: `None` restores the transport's default.
    pub fn set_ssl(&self, ssl: Option<bool>) -> &Self {
        *self.ssl.lock().unwrap_or_else(PoisonError::into_inner) = ssl;
        self
    }

    /// `getHttpScheme()`.
    pub fn http_scheme(&self) -> &'static str {
        let ssl = *self.ssl.lock().unwrap_or_else(PoisonError::into_inner);
        if ssl.unwrap_or(self.default_ssl) {
            "https"
        } else {
            "http"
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

    /// `$this->host` and `$this->port`, for a transport that overrides
    /// `getEndpoint()`.
    pub fn host_and_port(&self) -> (Option<String>, Option<i64>) {
        self.endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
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

/// `$message instanceof M && (null === $message->getOptions() ||
/// $message->getOptions() instanceof O)`: what most bridges' `supports()`
/// say.
pub fn supports_with_options<M: MessageInterface, O: Any>(message: &dyn MessageInterface) -> bool {
    message.downcast_ref::<M>().is_some()
        && message
            .options()
            .is_none_or(|options| (&*options as &dyn Any).is::<O>())
}

/// Writes `TransportInterface` and [`ConfigurableTransport`] for a
/// bridge's transport that extends `AbstractTransport`: the type has a
/// `base: AbstractTransport` field and the inherent methods
/// `do_send(&self, &SharedMessage) -> Result<SentMessage>`,
/// `supports_message(&dyn MessageInterface) -> bool` (an associated
/// function; with `abstract_transport!(Ty, &self)` a method, for a
/// `supports()` that reads the transport's state) and
/// `dsn_string(&self) -> String` (`__toString()`).
#[macro_export]
macro_rules! abstract_transport {
    ($ty:ty) => {
        $crate::abstract_transport!(@impl $ty, |_this, message| <$ty>::supports_message(message));
    };
    // `supports()` reads the transport's state: `supports_message(&self, ..)`.
    ($ty:ty, &self) => {
        $crate::abstract_transport!(@impl $ty, |this, message| this.supports_message(message));
    };
    (@impl $ty:ty, |$this:ident, $message:ident| $supports:expr) => {
        impl $crate::transport::TransportInterface for $ty {
            fn send(
                &self,
                message: &$crate::message::SharedMessage,
            ) -> $crate::Result<Option<$crate::message::SentMessage>> {
                self.base
                    .send(message, |message| self.do_send(message))
                    .map(Some)
            }

            fn supports(&self, message: &dyn $crate::message::MessageInterface) -> bool {
                let ($this, $message) = (self, message);
                $supports
            }

            fn to_string(&self) -> String {
                self.dsn_string()
            }
        }

        impl $crate::transport::ConfigurableTransport for $ty {
            fn abstract_transport(&self) -> &$crate::transport::AbstractTransport {
                &self.base
            }
        }
    };
}

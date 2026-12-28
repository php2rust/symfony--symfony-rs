//! Port of Symfony\Component\HttpClient\HttplugClient.php: a php-http
//! client (sync and async) and PSR-17 factory on an
//! [`HttpClientInterface`].
//!
//! As for [`Psr18Client`](crate::Psr18Client), the default PSR-17 factory
//! is Nyholm's [`Psr17Factory`] (php-http/discovery is not ported), and
//! `createRequest()`/`createUri()` need the response factory to be a
//! request or URI factory. guzzlehttp/promises is always there, so the
//! promise pool always exists.
//!
//! `sendAsyncRequest()` gives an [`HttplugPromise`]; its value is a
//! [`Psr7ResponseObject`] of the response factory's response, its
//! rejection a php-http `NetworkException` (or the exception thrown). A
//! clone made by `withOptions()` shares the wait loop and its pool, as the
//! PHP clone does. Dropping the client waits for its pending promises, as
//! `__destruct()` does; what that wait throws is lost.
//!
//! Upstream: symfony/http-client HttplugClient.php

use std::{error, fmt, sync};

use guzzle_promises::promise_interface::thunk;
use guzzle_promises::{Promise as GuzzlePromise, RejectedPromise as GuzzleRejectedPromise};
use nyholm_psr7::Psr17Factory;
use php_http_httplug::exception::Request as HttplugRequest;
use php_http_httplug::{
    HttpAsyncClient, HttpClient as HttplugHttpClient, NetworkException, RequestException,
};
use php_http_promise::{PromiseRef, Throws};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use psr_http_client::{
    ClientExceptionInterface, ClientInterface, NetworkExceptionInterface, RequestExceptionInterface,
};
use psr_http_factory::{
    RequestFactoryInterface, ResponseFactoryInterface, StreamFactoryInterface, UriArg,
    UriFactoryInterface,
};
use psr_http_message::{RequestInterface, Stream, Uri};

use crate::contracts::{HttpClientInterface, Response};
use crate::exception::{Exception, Result};
use crate::http_client::HttpClient;
use crate::internal::follow_redirects_trait::escape_braces;
use crate::internal::httplug_wait_loop::{
    HttplugWaitLoop, Psr7ResponseObject, create_psr7_response,
};
use crate::native_http_client::NativeHttpClient;
use crate::psr18_client::{headers_array, request_body};
use crate::response::httplug_promise::HttplugPromise;

/// `TransportExceptionInterface`.
const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `HttplugClient`.
pub struct HttplugClient<C = NativeHttpClient, R = Psr17Factory, S = Psr17Factory> {
    client: sync::Arc<C>,
    auto_upgrade_http_version: bool,
    wait_loop: sync::Arc<HttplugWaitLoop<R, S>>,
    /// `$this->wait()` for the destructor, which has no trait bounds.
    destruct: sync::Arc<dyn Fn() + Send + Sync>,
}

impl HttplugClient {
    /// `new HttplugClient()`: `HttpClient::create()` and Nyholm's
    /// factories.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn create() -> Result<Self> {
        Ok(Self::new(HttpClient::create(PhpArray::new(), 6, 50)?))
    }
}

impl<C: HttpClientInterface + 'static> HttplugClient<C> {
    /// `new HttplugClient($client)`: Nyholm's factories.
    pub fn new(client: C) -> Self {
        Self::with_factories(client, Psr17Factory, Psr17Factory)
    }
}

/// What the methods of [`HttplugClient`] throw.
#[derive(Debug)]
pub enum HttplugException {
    /// `Http\Client\Exception\NetworkException`.
    Network(NetworkException),
    /// `Http\Client\Exception\RequestException`.
    Request(RequestException),
    /// Any other exception, which upstream lets through.
    Other(Exception),
}

impl HttplugException {
    /// The exception as a PHP object.
    pub fn into_value(self) -> Value {
        match self {
            Self::Network(e) => e.into_value(),
            Self::Request(e) => e.into_value(),
            Self::Other(e) => e.into_value(),
        }
    }
}

impl fmt::Display for HttplugException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(e) => e.fmt(f),
            Self::Request(e) => e.fmt(f),
            Self::Other(e) => e.fmt(f),
        }
    }
}

impl error::Error for HttplugException {}

impl ClientExceptionInterface for HttplugException {
    fn as_request_exception(&self) -> Option<&dyn RequestExceptionInterface> {
        match self {
            Self::Request(e) => Some(e),
            _ => None,
        }
    }

    fn as_network_exception(&self) -> Option<&dyn NetworkExceptionInterface> {
        match self {
            Self::Network(e) => Some(e),
            _ => None,
        }
    }
}

impl<C, R, S> HttplugClient<C, R, S>
where
    C: HttpClientInterface + 'static,
    R: ResponseFactoryInterface + Send + Sync + 'static,
    R::Response: Send + Sync + 'static,
    S: StreamFactoryInterface + Send + Sync + 'static,
{
    /// `new HttplugClient($client, $responseFactory, $streamFactory)`.
    pub fn with_factories(client: C, response_factory: R, stream_factory: S) -> Self {
        let client = sync::Arc::new(client);
        let shared: sync::Arc<dyn HttpClientInterface> = client.clone();
        let wait_loop = sync::Arc::new(HttplugWaitLoop::new(
            shared,
            response_factory,
            stream_factory,
        ));
        let weak = sync::Arc::downgrade(&wait_loop);
        Self {
            client,
            auto_upgrade_http_version: true,
            wait_loop,
            destruct: sync::Arc::new(move || {
                if let Some(wait_loop) = weak.upgrade() {
                    let _ = wait_loop.wait(None, None, None);
                }
            }),
        }
    }

    /// `withOptions($options)`: the `auto_upgrade_http_version` option is
    /// the client's own; the others go to the HTTP client. The clone
    /// shares the wait loop.
    ///
    /// # Errors
    ///
    /// What the HTTP client's `withOptions()` throws.
    pub fn with_options(&self, mut options: PhpArray) -> Result<Self> {
        let auto_upgrade_http_version = options
            .remove(&"auto_upgrade_http_version".into())
            .map_or(self.auto_upgrade_http_version, |value| value.is_truthy());
        Ok(Self {
            client: sync::Arc::new(self.client.with_options(options)?),
            auto_upgrade_http_version,
            wait_loop: sync::Arc::clone(&self.wait_loop),
            destruct: sync::Arc::clone(&self.destruct),
        })
    }

    /// `wait($maxDuration, $idleTimeout)`: the count of promises still
    /// pending.
    ///
    /// # Errors
    ///
    /// What the event loop throws.
    pub fn wait(&self, max_duration: Option<f64>, idle_timeout: Option<f64>) -> Throws<i64> {
        self.wait_loop.wait(None, max_duration, idle_timeout)
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.client.reset();
    }

    /// `reset(true)`.
    pub fn shutdown(&self) {
        self.client.shutdown();
    }

    /// `sendPsr7Request($request, $buffer)`.
    fn send_psr7_request(
        &self,
        request: &dyn RequestInterface,
        handle: impl FnOnce() -> HttplugRequest,
        buffer: Option<bool>,
    ) -> std::result::Result<Response, HttplugException> {
        let send = || -> Result<Response> {
            let mut headers = headers_array(request);
            let body = request_body(request, &mut headers)?;

            let mut options = PhpArray::new();
            options.insert("headers", Value::Array(headers));
            options.insert("body", body);
            options.insert("buffer", buffer.map_or(Value::Null, Value::Bool));

            let version = request.get_protocol_version();
            if !self.auto_upgrade_http_version || version.as_bytes() == b"1.0" {
                options.insert("http_version", Value::String(version));
            }

            let uri = request.get_uri().to_php_string();
            let method = request.get_method();
            self.client.request(
                &String::from_utf8_lossy(method.as_bytes()),
                // PSR-7 URIs are not URI templates
                &escape_braces(uri.as_bytes()),
                options,
            )
        };
        send().map_err(|e| {
            if e.is_a("InvalidArgumentException") {
                HttplugException::Request(RequestException::new(
                    e.message().clone(),
                    handle(),
                    Some(e.into_value()),
                ))
            } else if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) {
                HttplugException::Network(NetworkException::new(
                    e.message().clone(),
                    handle(),
                    Some(e.into_value()),
                ))
            } else {
                HttplugException::Other(e)
            }
        })
    }
}

/// The request as the shared handle a php-http exception holds.
fn handle<Q: RequestInterface + Clone + Send + Sync + 'static>(request: &Q) -> HttplugRequest {
    sync::Arc::new(request.clone())
}

impl<C, R, S, Q> ClientInterface<Q> for HttplugClient<C, R, S>
where
    C: HttpClientInterface + 'static,
    R: ResponseFactoryInterface + Send + Sync + 'static,
    R::Response: Send + Sync + 'static,
    S: StreamFactoryInterface + Send + Sync + 'static,
    Q: RequestInterface + Clone + Send + Sync + 'static,
{
    type Response = R::Response;
    type Error = HttplugException;

    /// `sendRequest($request)`: the whole response, read.
    fn send_request(&self, request: &Q) -> std::result::Result<Self::Response, Self::Error> {
        let response = self.send_psr7_request(request, || handle(request), None)?;
        create_psr7_response(
            self.wait_loop.response_factory(),
            self.wait_loop.stream_factory(),
            self.wait_loop.client(),
            response,
            true,
        )
        .map_err(|e| {
            if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) {
                HttplugException::Network(NetworkException::new(
                    e.message().clone(),
                    handle(request),
                    Some(e.into_value()),
                ))
            } else {
                HttplugException::Other(e)
            }
        })
    }
}

impl<C, R, S, Q> HttplugHttpClient<Q> for HttplugClient<C, R, S>
where
    C: HttpClientInterface + 'static,
    R: ResponseFactoryInterface + Send + Sync + 'static,
    R::Response: Send + Sync + 'static,
    S: StreamFactoryInterface + Send + Sync + 'static,
    Q: RequestInterface + Clone + Send + Sync + 'static,
{
}

impl<C, R, S, Q> HttpAsyncClient<Q> for HttplugClient<C, R, S>
where
    C: HttpClientInterface + 'static,
    R: ResponseFactoryInterface + Send + Sync + 'static,
    R::Response: Send + Sync + 'static,
    S: StreamFactoryInterface + Send + Sync + 'static,
    Q: RequestInterface + Clone + Send + Sync + 'static,
{
    /// `sendAsyncRequest($request)`: a pending promise; a
    /// `NetworkException` gives a rejected one.
    fn send_async_request(&self, request: &Q) -> Throws<PromiseRef> {
        let response = match self.send_psr7_request(request, || handle(request), Some(true)) {
            Ok(response) => response,
            Err(HttplugException::Network(e)) => {
                let rejected = GuzzleRejectedPromise::new(e.into_value())?;
                return Ok(HttplugPromise::new(rejected));
            }
            Err(e) => return Err(e.into_value()),
        };

        let wait_fn = {
            let wait_loop = sync::Arc::clone(&self.wait_loop);
            let response = sync::Arc::clone(&response);
            thunk(move || wait_loop.wait(Some(&response), None, None).map(|_| ()))
        };
        let cancel_fn = {
            let wait_loop = sync::Arc::clone(&self.wait_loop);
            let response = sync::Arc::clone(&response);
            thunk(move || {
                response.cancel();
                wait_loop.remove(&response);
                Ok(())
            })
        };
        let promise = GuzzlePromise::new(Some(wait_fn), Some(cancel_fn));

        self.wait_loop
            .add(response, handle(request), sync::Arc::clone(&promise));

        Ok(HttplugPromise::new(promise))
    }
}

impl<C, R: RequestFactoryInterface, S> RequestFactoryInterface for HttplugClient<C, R, S> {
    type Request = R::Request;

    /// `createRequest($method, $uri)`: the response factory's.
    fn create_request(
        &self,
        method: &[u8],
        uri: UriArg,
    ) -> std::result::Result<Self::Request, Thrown> {
        self.wait_loop
            .response_factory()
            .create_request(method, uri)
    }
}

impl<C, R: UriFactoryInterface, S> UriFactoryInterface for HttplugClient<C, R, S> {
    /// `createUri($uri)`: the response factory's.
    fn create_uri(&self, uri: &[u8]) -> std::result::Result<Uri, Thrown> {
        self.wait_loop.response_factory().create_uri(uri)
    }
}

impl<C, R, S: StreamFactoryInterface> StreamFactoryInterface for HttplugClient<C, R, S> {
    /// `createStream($content)`.
    fn create_stream(&self, content: &[u8]) -> std::result::Result<Stream, Thrown> {
        self.wait_loop.stream_factory().create_stream(content)
    }

    fn create_stream_from_file(
        &self,
        filename: &[u8],
        mode: &[u8],
    ) -> std::result::Result<Stream, Thrown> {
        self.wait_loop
            .stream_factory()
            .create_stream_from_file(filename, mode)
    }

    fn create_stream_from_resource(
        &self,
        resource: php2rs_compatibility_tools::value::stream::Resource,
    ) -> std::result::Result<Stream, Thrown> {
        self.wait_loop
            .stream_factory()
            .create_stream_from_resource(resource)
    }
}

impl<C, R, S> Drop for HttplugClient<C, R, S> {
    /// `__destruct()`: `$this->wait()`.
    fn drop(&mut self) {
        (self.destruct)();
    }
}

/// `Psr7ResponseObject` of the response factory's response.
pub type HttplugResponse<R = Psr17Factory> =
    Psr7ResponseObject<<R as ResponseFactoryInterface>::Response>;

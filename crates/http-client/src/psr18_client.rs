//! Port of Symfony\Component\HttpClient\Psr18Client.php: a PSR-18 client
//! and PSR-17 factory on an [`HttpClientInterface`].
//!
//! PHP picks the PSR-17 factories at run time: the ones given, else
//! php-http/discovery's, else Nyholm's. php-http/discovery is not ported,
//! so the default is Nyholm's [`Psr17Factory`]. `createRequest()` and
//! `createUri()` use the response factory when it is also a request or URI
//! factory; here they need it to be one (no run-time `instanceof` on a
//! type parameter). The response body is a
//! [`BodyStream`](crate::internal::httplug_wait_loop::BodyStream), not the
//! stream factory's stream (see
//! [`create_psr7_response`]).
//!
//! `sendRequest()` catches the `TransportExceptionInterface` exceptions;
//! any other exception passes through as [`Psr18Exception::Other`].
//!
//! Upstream: symfony/http-client Psr18Client.php

use std::{error, fmt, sync};

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::ops::compare;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use psr_http_client::{
    ClientExceptionInterface, ClientInterface, NetworkExceptionInterface, RequestExceptionInterface,
};
use psr_http_factory::{
    RequestFactoryInterface, ResponseFactoryInterface, StreamFactoryInterface, UriArg,
    UriFactoryInterface,
};
use psr_http_message::{RequestInterface, Stream, Stream as PsrStream, Uri, Whence};

use crate::contracts::HttpClientInterface;
use crate::exception::{Exception, Result};
use crate::http_client::HttpClient;
use crate::http_client_trait::{BodyCallback, CHUNK_SIZE};
use crate::internal::follow_redirects_trait::escape_braces;
use crate::internal::httplug_wait_loop::create_psr7_response;
use crate::native_http_client::NativeHttpClient;

/// `TransportExceptionInterface`.
const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// A request the exceptions keep.
pub type BoxedRequest = Box<dyn RequestInterface + Send + Sync>;

/// `Psr18Client`.
pub struct Psr18Client<C = NativeHttpClient, R = Psr17Factory, S = Psr17Factory> {
    client: sync::Arc<C>,
    response_factory: R,
    stream_factory: S,
    auto_upgrade_http_version: bool,
}

impl Psr18Client {
    /// `new Psr18Client()`: `HttpClient::create()` and Nyholm's factories.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn create() -> Result<Self> {
        Ok(Self::new(HttpClient::create(PhpArray::new(), 6, 50)?))
    }
}

impl<C: HttpClientInterface> Psr18Client<C> {
    /// `new Psr18Client($client)`: Nyholm's factories.
    pub fn new(client: C) -> Self {
        Self::with_factories(client, Psr17Factory, Psr17Factory)
    }
}

impl<C: HttpClientInterface, R, S> Psr18Client<C, R, S> {
    /// `new Psr18Client($client, $responseFactory, $streamFactory)`.
    pub fn with_factories(client: C, response_factory: R, stream_factory: S) -> Self {
        Self {
            client: sync::Arc::new(client),
            response_factory,
            stream_factory,
            auto_upgrade_http_version: true,
        }
    }

    /// `withOptions($options)`: the `auto_upgrade_http_version` option is
    /// the client's own; the others go to the HTTP client.
    ///
    /// # Errors
    ///
    /// What the HTTP client's `withOptions()` throws.
    pub fn with_options(&self, mut options: PhpArray) -> Result<Self>
    where
        R: Clone,
        S: Clone,
    {
        let auto_upgrade_http_version = options
            .remove(&"auto_upgrade_http_version".into())
            .map_or(self.auto_upgrade_http_version, |value| value.is_truthy());
        Ok(Self {
            client: sync::Arc::new(self.client.with_options(options)?),
            response_factory: self.response_factory.clone(),
            stream_factory: self.stream_factory.clone(),
            auto_upgrade_http_version,
        })
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.client.reset();
    }

    /// `reset(true)`.
    pub fn shutdown(&self) {
        self.client.shutdown();
    }
}

impl<C, R: RequestFactoryInterface, S> RequestFactoryInterface for Psr18Client<C, R, S> {
    type Request = R::Request;

    /// `createRequest($method, $uri)`: the response factory's.
    fn create_request(
        &self,
        method: &[u8],
        uri: UriArg,
    ) -> std::result::Result<Self::Request, Thrown> {
        self.response_factory.create_request(method, uri)
    }
}

impl<C, R: UriFactoryInterface, S> UriFactoryInterface for Psr18Client<C, R, S> {
    /// `createUri($uri)`: the response factory's.
    fn create_uri(&self, uri: &[u8]) -> std::result::Result<Uri, Thrown> {
        self.response_factory.create_uri(uri)
    }
}

impl<C, R, S: StreamFactoryInterface> StreamFactoryInterface for Psr18Client<C, R, S> {
    /// `createStream($content)`: rewound when it can seek.
    fn create_stream(&self, content: &[u8]) -> std::result::Result<Stream, Thrown> {
        let stream = self.stream_factory.create_stream(content)?;
        if stream.is_seekable() {
            // A \RuntimeException is ignored.
            let _ = stream.seek(0, Whence::Set);
        }
        Ok(stream)
    }

    fn create_stream_from_file(
        &self,
        filename: &[u8],
        mode: &[u8],
    ) -> std::result::Result<Stream, Thrown> {
        self.stream_factory.create_stream_from_file(filename, mode)
    }

    fn create_stream_from_resource(
        &self,
        resource: php2rs_compatibility_tools::value::stream::Resource,
    ) -> std::result::Result<Stream, Thrown> {
        self.stream_factory.create_stream_from_resource(resource)
    }
}

/// `$headers` of `sendRequest()` (and `HttplugClient::sendPsr7Request()`):
/// `getHeaders()` as a PHP array.
pub(crate) fn headers_array(request: &dyn RequestInterface) -> PhpArray {
    let mut headers = PhpArray::new();
    for (name, values) in request.get_headers() {
        headers.insert(
            name,
            Value::Array(PhpArray::list(values.into_iter().map(Value::String))),
        );
    }
    headers
}

/// The `body` option of `sendRequest()`, and the `Content-Length` header it
/// adds.
pub(crate) fn request_body(
    request: &dyn RequestInterface,
    headers: &mut PhpArray,
) -> Result<Value> {
    let body = request.get_body();
    let zero = Value::Int(0);
    let less = |a: &Value, b: &Value| compare(a, b).is_lt();

    // `$request->getHeader('content-length')[0] ?? -1`.
    let mut size = request
        .get_header(b"content-length")
        .into_iter()
        .next()
        .map_or(Value::Int(-1), Value::String);
    if less(&size, &zero) {
        size = Value::Int(body.get_size().map_err(Exception::from)?.unwrap_or(-1));
        if less(&zero, &size) {
            headers.insert(
                "Content-Length",
                Value::Array(PhpArray::list([size.clone()])),
            );
        }
    }

    if size == zero || (less(&size, &zero) && !body.is_seekable() && body.eof()) {
        return Ok(Value::from(""));
    }
    if less(&zero, &size) && less(&size, &Value::Int(1 << 21)) {
        rewind(&body)?;
        return Ok(Value::String(body.get_contents().map_err(Exception::from)?));
    }

    let length = less(&zero, &size).then(|| int_cast(&size));
    Ok(stream_body(body, length))
}

/// Seeks the start of a body that can seek. A `\RuntimeException` counts
/// only when the body is not at its start.
fn rewind(body: &PsrStream) -> Result<()> {
    if !body.is_seekable() {
        return Ok(());
    }
    let Err(e) = body.seek(0, Whence::Set) else {
        return Ok(());
    };
    let e = Exception::from(e);
    if e.is_a("RuntimeException") && 0 == body.tell().map_err(Exception::from)? {
        return Ok(());
    }
    if !e.is_a("RuntimeException") {
        return Err(e);
    }
    Err(Exception::transport("Cannot rewind the request body.").with_previous(e))
}

/// The generator that reads a body stream, created with `$CHUNK_SIZE` by
/// `normalizeBody()`, which wraps it in a closure that gives its next
/// non-empty piece. `length` is the announced length of the body.
pub(crate) fn stream_body(body: PsrStream, mut length: Option<i64>) -> Value {
    let mut started = false;
    let size = i64::try_from(CHUNK_SIZE).unwrap_or(i64::MAX);
    BodyCallback::object(move |_| {
        if !started {
            started = true;
            rewind(&body)?;
        }
        while !body.eof() {
            let data = body.read(size).map_err(Exception::from)?;
            let data = data.as_bytes();

            if let Some(length) = &mut length {
                *length -= i64::try_from(data.len()).unwrap_or(i64::MAX);
                if 0 > *length {
                    return Err(Exception::transport(
                        "Uploaded stream is longer than expected.",
                    ));
                }
            }

            if !data.is_empty() {
                return Ok(data.to_vec());
            }
        }

        if length.is_some_and(|length| 0 != length) {
            return Err(Exception::transport(
                "Uploaded stream is shorter than expected.",
            ));
        }

        Ok(Vec::new())
    })
}

impl<C, R, S, Q> ClientInterface<Q> for Psr18Client<C, R, S>
where
    C: HttpClientInterface + 'static,
    R: ResponseFactoryInterface,
    S: StreamFactoryInterface,
    Q: RequestInterface + Clone + Send + Sync + 'static,
{
    type Response = R::Response;
    type Error = Psr18Exception;

    /// `sendRequest($request)`.
    fn send_request(&self, request: &Q) -> std::result::Result<Self::Response, Self::Error> {
        self.try_send(request).map_err(|e| {
            if !e.is_a(TRANSPORT_EXCEPTION_INTERFACE) {
                Psr18Exception::Other(e)
            } else if e.is_a("InvalidArgumentException") {
                Psr18Exception::Request(Psr18RequestException::new(e, Box::new(request.clone())))
            } else {
                Psr18Exception::Network(Psr18NetworkException::new(e, Box::new(request.clone())))
            }
        })
    }
}

impl<C, R, S> Psr18Client<C, R, S>
where
    C: HttpClientInterface + 'static,
    R: ResponseFactoryInterface,
    S: StreamFactoryInterface,
{
    /// The `try` block of `sendRequest()`.
    fn try_send(&self, request: &dyn RequestInterface) -> Result<R::Response> {
        let mut headers = headers_array(request);
        let body = request_body(request, &mut headers)?;

        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("body", body);

        let version = request.get_protocol_version();
        if !self.auto_upgrade_http_version || version.as_bytes() == b"1.0" {
            options.insert("http_version", Value::String(version));
        }

        let uri = request.get_uri().to_php_string();
        let method = request.get_method();
        let response = self.client.request(
            &String::from_utf8_lossy(method.as_bytes()),
            // PSR-7 URIs are not URI templates
            &escape_braces(uri.as_bytes()),
            options,
        )?;

        let client: sync::Arc<dyn HttpClientInterface> = self.client.clone();
        create_psr7_response(
            &self.response_factory,
            &self.stream_factory,
            client,
            response,
            false,
        )
    }
}

/// What `sendRequest()` throws.
#[derive(Debug)]
pub enum Psr18Exception {
    /// `Psr18NetworkException`.
    Network(Psr18NetworkException),
    /// `Psr18RequestException`.
    Request(Psr18RequestException),
    /// An exception that is not a `TransportExceptionInterface`, which
    /// upstream does not catch.
    Other(Exception),
}

impl fmt::Display for Psr18Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(e) => e.fmt(f),
            Self::Request(e) => e.fmt(f),
            Self::Other(e) => e.fmt(f),
        }
    }
}

impl error::Error for Psr18Exception {}

impl ClientExceptionInterface for Psr18Exception {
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

macro_rules! psr18_exception {
    ($name:ident, $class:literal, $interface:ident) => {
        #[doc = concat!("`", $class, "`: the transport exception's message, code 0 and the")]
        /// transport exception as the previous one.
        pub struct $name {
            previous: Exception,
            request: BoxedRequest,
        }

        impl $name {
            /// The fully qualified class name.
            pub const CLASS: &'static str = $class;

            /// `new X($e, $request)`.
            pub fn new(e: Exception, request: BoxedRequest) -> Self {
                Self {
                    previous: e,
                    request,
                }
            }

            /// `getMessage()`.
            pub const fn message(&self) -> &PhpString {
                self.previous.message()
            }

            /// `getCode()`.
            pub const fn code(&self) -> i64 {
                0
            }

            /// `getPrevious()`.
            pub const fn previous(&self) -> &Exception {
                &self.previous
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}: {}", Self::CLASS, self.message())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(self, f)
            }
        }

        impl error::Error for $name {
            fn source(&self) -> Option<&(dyn error::Error + 'static)> {
                Some(&self.previous)
            }
        }

        impl ClientExceptionInterface for $name {}

        impl $interface for $name {
            /// `getRequest()`.
            fn get_request(&self) -> &dyn RequestInterface {
                &*self.request
            }
        }
    };
}

psr18_exception!(
    Psr18NetworkException,
    "Symfony\\Component\\HttpClient\\Psr18NetworkException",
    NetworkExceptionInterface
);
psr18_exception!(
    Psr18RequestException,
    "Symfony\\Component\\HttpClient\\Psr18RequestException",
    RequestExceptionInterface
);

//! Port of Symfony\Component\HttpClient\MockHttpClient.php: a client that
//! makes no request and answers with mock responses.
//!
//! The response factory is a response, a callback, or a sequence of
//! responses and callbacks, as PHP accepts. A callback gets the method, the
//! resolved URL and the options, and returns a [`Returned`] value: a
//! response, or any other PHP value (which PHP refuses with a message
//! naming its type).
//!
//! Upstream: symfony/http-client MockHttpClient.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::net::validate_ip;
use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
use crate::http_client_trait::{
    HttpClientTrait, UrlParts, call_pre_connect, dns_lookup, pre_connect_option,
};
use crate::response::mock_response::MockResponse;

/// What a factory callback returns.
pub enum Returned {
    /// A response.
    Response(Response),
    /// Any other value.
    Value(Value),
}

impl<R: crate::contracts::ResponseInterface> From<Arc<R>> for Returned {
    fn from(response: Arc<R>) -> Self {
        Self::Response(response)
    }
}

/// A factory callback: `($method, $url, $options)`.
pub type FactoryFn = Arc<dyn Fn(&str, &[u8], &PhpArray) -> Result<Returned> + Send + Sync>;

/// One entry of a factory sequence.
pub enum FactoryItem {
    /// A response.
    Response(Response),
    /// A callback.
    Callback(FactoryFn),
    /// Any other value.
    Value(Value),
}

impl<R: crate::contracts::ResponseInterface> From<Arc<R>> for FactoryItem {
    fn from(response: Arc<R>) -> Self {
        Self::Response(response)
    }
}

/// The response factory.
pub enum ResponseFactory {
    /// `null`: an empty 200 response for every request.
    None,
    /// A callable.
    Callback(FactoryFn),
    /// A response, an array or an iterator of responses and callbacks.
    Sequence(Box<dyn Iterator<Item = FactoryItem> + Send>),
}

impl ResponseFactory {
    /// A callback factory.
    pub fn callback(
        f: impl Fn(&str, &[u8], &PhpArray) -> Result<Returned> + Send + Sync + 'static,
    ) -> Self {
        Self::Callback(Arc::new(f))
    }

    /// One response, `[$response]` in PHP.
    pub fn response(response: impl Into<FactoryItem>) -> Self {
        Self::sequence([response.into()])
    }

    /// A sequence of responses and callbacks.
    pub fn sequence<I>(items: I) -> Self
    where
        I: IntoIterator<Item = FactoryItem>,
        I::IntoIter: Send + 'static,
    {
        Self::Sequence(Box::new(items.into_iter()))
    }
}

/// `MockHttpClient`.
pub struct MockHttpClient {
    response_factory: Arc<Mutex<ResponseFactory>>,
    requests_count: AtomicI64,
    default_options: PhpArray,
    trait_: HttpClientTrait,
}

const CLASS: &str = "Symfony\\Component\\HttpClient\\MockHttpClient";

impl MockHttpClient {
    /// `new MockHttpClient($responseFactory, $baseUri)`; PHP's default base
    /// URI is `https://example.com`.
    pub fn new(response_factory: ResponseFactory, base_uri: Option<&str>) -> Self {
        let mut default_options = PhpArray::new();
        default_options.insert("base_uri", base_uri.map_or(Value::Null, Value::from));
        Self {
            response_factory: Arc::new(Mutex::new(response_factory)),
            requests_count: AtomicI64::new(0),
            default_options,
            trait_: HttpClientTrait::new(CLASS),
        }
    }

    /// `new MockHttpClient($responseFactory)`, with PHP's default base URI.
    pub fn with_factory(response_factory: ResponseFactory) -> Self {
        Self::new(response_factory, Some("https://example.com"))
    }

    /// `setResponseFactory($responseFactory)`.
    pub fn set_response_factory(&self, response_factory: ResponseFactory) {
        *self
            .response_factory
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = response_factory;
    }

    /// `request()`, giving the response as a [`MockResponse`].
    ///
    /// # Errors
    ///
    /// What `prepareRequest()` and the factory throw, or a
    /// `TransportException` when the factory has no response left or gives
    /// something else.
    pub fn request_mock(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> Result<Arc<MockResponse>> {
        let (url, options) = self.trait_.prepare_request(
            Some(method.as_bytes()),
            Some(url),
            options,
            &self.default_options,
            true,
        )?;
        let url = url.unwrap_or_default();
        let (host, port) = host_and_port(&url);
        let url = url.implode();

        if let Some(pre_connect) = pre_connect_option(&options) {
            // No connection is made, but the host is checked like transports do before they connect
            let accept = |ip: &str| call_pre_connect(&pre_connect, ip, &host, port, &url);
            let literal = host.trim_matches(['[', ']']);
            let resolved = match options.get(&Key::from("resolve")) {
                Some(Value::Array(resolve)) => resolve
                    .get(&Key::from(host.as_str()))
                    .and_then(Value::to_php_string),
                _ => None,
            };

            if validate_ip(literal.as_bytes(), true, true) {
                accept(literal)?;
            } else if let Some(ip) = resolved {
                accept(&ip.to_string_lossy())?;
            } else {
                dns_lookup(&host, Some(&accept))?;
            }
        }

        let returned = {
            let mut factory = self
                .response_factory
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            match &mut *factory {
                ResponseFactory::None => Returned::Response(MockResponse::new("", PhpArray::new())),
                ResponseFactory::Callback(f) => {
                    let f = Arc::clone(f);
                    drop(factory);
                    f(method, &url, &options)?
                }
                ResponseFactory::Sequence(items) => match items.next() {
                    None => {
                        let message = if self.requests_count.load(Ordering::Relaxed) == 0 {
                            "The response factory iterator passed to MockHttpClient is empty."
                        } else {
                            "No more response left in the response factory iterator passed to MockHttpClient: the number of requests exceeds the number of responses."
                        };
                        return Err(Exception::transport(message));
                    }
                    Some(FactoryItem::Response(response)) => Returned::Response(response),
                    Some(FactoryItem::Value(value)) => Returned::Value(value),
                    Some(FactoryItem::Callback(f)) => {
                        drop(factory);
                        f(method, &url, &options)?
                    }
                },
            }
        };
        self.requests_count.fetch_add(1, Ordering::Relaxed);

        let response = match returned {
            Returned::Response(response) => response,
            Returned::Value(value) => {
                return Err(Exception::transport(format!(
                    "The response factory passed to MockHttpClient must return/yield an instance of ResponseInterface, \"{}\" given.",
                    value.debug_type()
                )));
            }
        };

        MockResponse::from_request(method, &url, options, response)
    }

    /// `stream()` over mock responses.
    #[expect(clippy::unused_self, reason = "PHP's stream() is an instance method")]
    pub fn stream_mock(
        &self,
        responses: Vec<Arc<MockResponse>>,
        timeout: Option<f64>,
    ) -> ResponseStream {
        Box::new(MockResponse::stream(responses, timeout))
    }

    /// `getRequestsCount()`.
    pub fn get_requests_count(&self) -> i64 {
        self.requests_count.load(Ordering::Relaxed)
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.requests_count.store(0, Ordering::Relaxed);
    }
}

/// The host of the URL, and its port or the default one of its scheme.
fn host_and_port(url: &UrlParts) -> (String, i64) {
    let parsed = parse_url(url.authority.as_deref().unwrap_or_default()).unwrap_or_default();
    let default_port = if url.scheme.as_deref() == Some(b"http:") {
        80
    } else {
        443
    };
    (
        String::from_utf8_lossy(&parsed.host.unwrap_or_default()).into_owned(),
        parsed
            .port
            .filter(|&port| 0 != port)
            .unwrap_or(default_port),
    )
}
impl HttpClientInterface for MockHttpClient {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn reset(&self) {
        Self::reset(self);
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        Ok(self.request_mock(method, url, options)?)
    }

    /// Responses of another client make the stream fail, as PHP's
    /// `MockResponse::schedule()` does with its type check.
    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        let mut mocks = Vec::with_capacity(responses.len());
        for response in responses {
            let Ok(mock) = response.into_any().downcast::<MockResponse>() else {
                let error = Exception::other(
                    "TypeError",
                    "Symfony\\Component\\HttpClient\\Response\\MockResponse::schedule(): Argument #1 ($response) must be of type Symfony\\Component\\HttpClient\\Response\\MockResponse",
                );
                return Box::new(std::iter::once(Err(error)));
            };
            mocks.push(mock);
        }
        self.stream_mock(mocks, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            response_factory: Arc::clone(&self.response_factory),
            requests_count: AtomicI64::new(self.get_requests_count()),
            default_options: self
                .trait_
                .with_options(options, &self.default_options, true)?,
            trait_: self.trait_.clone(),
        })
    }
}

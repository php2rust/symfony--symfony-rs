//! Port of Symfony\Component\HttpClient\Tests\RetryableHttpClientTest.php.
//!
//! Upstream's anonymous strategies are [`Anonymous`] values: a
//! `shouldRetry()` closure over a `GenericRetryStrategy` (or a delay of 0
//! for the ones that only implement the interface). Its anonymous
//! `AsyncDecoratorTrait` clients are [`PlainAsyncDecorator`].
//!
//! Upstream: symfony/http-client Tests/RetryableHttpClientTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use php_value::{PhpArray, Value};
use symfony_http_client::response::{AsyncContext, AsyncResponse};
use symfony_http_client::retry::generic_retry_strategy::default_retry_status_codes;
use symfony_http_client::retry::{GenericRetryStrategy, RetryStrategyInterface};
use symfony_http_client::{
    Exception, FactoryItem, HttpClient, HttpClientInterface, MockHttpClient, MockResponse,
    NativeHttpClient, Response, ResponseFactory, ResponseStream, RetryableHttpClient,
    async_decorator_trait,
};
use symfony_http_client_contracts::test::test_http_server::TestHttpServer;

use crate::http_client_test_case::{expect_exception, options, request, set_up, text};
use crate::php::{assoc, list, s};
use crate::test_logger::TestLogger;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";
const TRANSPORT_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

type ShouldRetry =
    dyn Fn(&AsyncContext, Option<&[u8]>, Option<&Exception>) -> Option<bool> + Send + Sync;

/// An anonymous strategy: `shouldRetry()` from a closure, `getDelay()`
/// from the `GenericRetryStrategy` it extends.
struct Anonymous {
    should_retry: Box<ShouldRetry>,
    parent: GenericRetryStrategy,
    class: &'static str,
}

impl Anonymous {
    /// `new class(...) extends GenericRetryStrategy`.
    fn extending(
        parent: GenericRetryStrategy,
        should_retry: impl Fn(&AsyncContext, Option<&[u8]>, Option<&Exception>) -> Option<bool>
        + Send
        + Sync
        + 'static,
    ) -> Arc<dyn RetryStrategyInterface> {
        Arc::new(Self {
            should_retry: Box::new(should_retry),
            parent,
            class: "Symfony\\Component\\HttpClient\\Retry\\GenericRetryStrategy@anonymous",
        })
    }

    /// `new class implements RetryStrategyInterface` with a delay of 0.
    fn implementing(
        should_retry: impl Fn(&AsyncContext, Option<&[u8]>, Option<&Exception>) -> Option<bool>
        + Send
        + Sync
        + 'static,
    ) -> Arc<dyn RetryStrategyInterface> {
        Arc::new(Self {
            should_retry: Box::new(should_retry),
            parent: GenericRetryStrategy::new(PhpArray::new(), 0, 1.0, 0, 0.0).unwrap(),
            class: "Symfony\\Component\\HttpClient\\Retry\\RetryStrategyInterface@anonymous",
        })
    }
}

impl RetryStrategyInterface for Anonymous {
    fn should_retry(
        &self,
        context: &AsyncContext,
        response_content: Option<&[u8]>,
        exception: Option<&Exception>,
    ) -> Result<Option<bool>, Exception> {
        Ok((self.should_retry)(context, response_content, exception))
    }

    fn get_delay(
        &self,
        context: &AsyncContext,
        response_content: Option<&[u8]>,
        exception: Option<&Exception>,
    ) -> Result<i64, Exception> {
        self.parent.get_delay(context, response_content, exception)
    }

    fn class(&self) -> &str {
        self.class
    }
}

/// `new class($client) implements HttpClientInterface { use
/// AsyncDecoratorTrait; ... }` whose responses are `AsyncResponse`s with no
/// passthru.
struct PlainAsyncDecorator<C> {
    client: Arc<C>,
}

impl<C: HttpClientInterface + 'static> PlainAsyncDecorator<C> {
    fn new(client: C) -> Self {
        Self {
            client: Arc::new(client),
        }
    }
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for PlainAsyncDecorator<C> {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        Ok(AsyncResponse::new(
            Arc::clone(&self.client) as Arc<dyn HttpClientInterface>,
            method,
            url,
            options,
            None,
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(
            responses,
            timeout,
            "Symfony\\Contracts\\HttpClient\\HttpClientInterface@anonymous",
        )
    }

    fn with_options(&self, options: PhpArray) -> Result<Self, Exception> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options)?),
        })
    }
}

fn code(http_code: i64) -> PhpArray {
    assoc([("http_code", Value::Int(http_code))])
}

fn mock(responses: Vec<(&'static str, PhpArray)>) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::sequence(
        responses
            .into_iter()
            .map(|(body, info)| FactoryItem::from(MockResponse::new(body, info))),
    ))
}

fn generic(status_codes: &[i64], delay_ms: i64) -> Arc<dyn RetryStrategyInterface> {
    let codes = PhpArray::list(status_codes.iter().map(|&c| Value::Int(c)));
    Arc::new(GenericRetryStrategy::with_codes(codes, delay_ms).unwrap())
}

fn base_uris(uris: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(uris))
}

#[test]
fn testRetryOnError() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("", code(200))]),
        Some(generic(&[500], 0)),
        1,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    assert_eq!(200, response.get_status_code().unwrap());
}

#[test]
fn testRetryRespectStrategy() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("", code(500)), ("", code(200))]),
        Some(generic(&[500], 0)),
        1,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    expect_exception(
        response.get_headers(true),
        "Symfony\\Component\\HttpClient\\Exception\\ServerException",
    );
}

#[test]
fn testRetryWithBody() {
    let client = RetryableHttpClient::new(
        mock(vec![("abc", code(500)), ("def", code(200))]),
        Some(Anonymous::extending(
            GenericRetryStrategy::with_codes(default_retry_status_codes(), 0).unwrap(),
            |context, response_content, _| {
                if 500 == context.get_status_code() && response_content.is_none() {
                    None
                } else {
                    Some(200 != context.get_status_code())
                }
            },
        )),
        2,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!("def", response.get_content(true).unwrap().to_string());
}

#[test]
fn testRetryWithBodyKeepContent() {
    let client = RetryableHttpClient::new(
        mock(vec![("my bad", code(400))]),
        Some(Anonymous::extending(
            GenericRetryStrategy::with_codes(PhpArray::list([Value::Int(400)]), 0).unwrap(),
            |_, response_content, _| {
                let response_content = response_content?;

                Some(b"my bad" != response_content)
            },
        )),
        1,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    assert_eq!(400, response.get_status_code().unwrap());
    assert_eq!("my bad", response.get_content(false).unwrap().to_string());
}

#[test]
fn testRetryWithBodyInvalid() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("", code(200))]),
        Some(Anonymous::extending(
            GenericRetryStrategy::with_codes(default_retry_status_codes(), 0).unwrap(),
            |_, _, _| None,
        )),
        1,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    let e = response.get_headers(true).unwrap_err();
    assert!(
        e.message()
            .to_string()
            .contains("must not return null when called with a body"),
        "{:?}",
        e.message()
    );
}

#[test]
fn testStreamNoRetry() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500))]),
        Some(generic(&[500], 0)),
        0,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    for item in client.stream(vec![Arc::clone(&response)], None) {
        let (_, chunk) = item.unwrap();
        if chunk.is_first().unwrap() {
            assert_eq!(500, response.get_status_code().unwrap());
        }
    }
}

#[test]
fn testRetryWithDnsIssue() {
    let _guard = set_up();
    let logger = Arc::new(TestLogger::default());
    let client = RetryableHttpClient::new(
        NativeHttpClient::default_client(),
        Some(Anonymous::extending(
            GenericRetryStrategy::with_codes(default_retry_status_codes(), 0).unwrap(),
            |_, _, _| panic!("should not be called"),
        )),
        2,
        Some(Arc::clone(&logger) as Arc<dyn psr_log::LoggerInterface>),
    );

    let response = request(
        &client,
        "GET",
        "http://does.not.exists/foo-bar",
        PhpArray::new(),
    );

    if let Err(e) = response.get_headers(true) {
        assert!(e.is_a(TRANSPORT_INTERFACE), "{e:?}");
        assert_eq!(
            "Could not resolve host \"does.not.exists\".",
            e.message().to_string()
        );
    }
    let logs = logger.logs.lock().unwrap();
    assert_eq!(2, logs.len());
    assert_eq!(
        "Try #1 after 0ms: Could not resolve host \"does.not.exists\".",
        logs[0]
    );
}

#[test]
fn testRetryWithDelay() {
    let retry_after = "0.46";

    let logger = Arc::new(TestLogger::default());
    let client = RetryableHttpClient::new(
        mock(vec![
            (
                "",
                assoc([
                    ("http_code", Value::Int(503)),
                    (
                        "response_headers",
                        Value::Array(assoc([("retry-after", s(retry_after))])),
                    ),
                ]),
            ),
            ("", code(200)),
        ]),
        Some(Arc::new(GenericRetryStrategy::default())),
        1,
        Some(Arc::clone(&logger) as Arc<dyn psr_log::LoggerInterface>),
    );

    request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    )
    .get_content(true)
    .unwrap();

    let context = logger.context.lock().unwrap();
    let delay = context
        .iter()
        .find(|(k, _)| "delay" == k)
        .map(|(_, v)| v.clone())
        .expect("the delay in the context");

    assert_eq!(psr_log::ContextValue::Value(Value::Int(460)), delay);
}

#[test]
fn testRetryOnErrorAssertContent() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("Test out content", code(200))]),
        Some(generic(&[500], 0)),
        1,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        "Test out content",
        response.get_content(true).unwrap().to_string()
    );
    assert_eq!(
        "Test out content",
        response.get_content(true).unwrap().to_string(),
        "Content should be buffered"
    );
}

/// `$strategy` of the timeout tests: records the call, never retries.
fn called_strategy() -> (Arc<AtomicBool>, Arc<dyn RetryStrategyInterface>) {
    let is_called = Arc::new(AtomicBool::new(false));
    let called = Arc::clone(&is_called);
    let strategy = Anonymous::implementing(move |_, _, _| {
        called.store(true, Ordering::SeqCst);

        Some(false)
    });
    (is_called, strategy)
}

fn timeout_request(client: &impl HttpClientInterface) {
    let response = request(
        client,
        "GET",
        "http://localhost:8057/timeout-header",
        options([("timeout", Value::Float(0.1))]),
    );

    expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
}

#[test]
fn testRetryOnTimeout() {
    let _guard = set_up();
    let client = HttpClient::create(PhpArray::new(), 6, 50).unwrap();

    TestHttpServer::start(8057).unwrap();

    let (is_called, strategy) = called_strategy();
    let client = RetryableHttpClient::new(client, Some(strategy), 3, None);
    timeout_request(&client);

    assert!(
        is_called.load(Ordering::SeqCst),
        "The HTTP retry strategy should be called"
    );
}

#[test]
fn testRetryWithMultipleBaseUris() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("Hit on second uri", code(200))]),
        Some(generic(&[500], 0)),
        1,
        None,
    );

    let response = request(
        &client,
        "GET",
        "foo-bar",
        options([(
            "base_uri",
            base_uris(vec![s("http://example.com/a/"), s("http://example.com/b/")]),
        )]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        "http://example.com/b/foo-bar",
        text(&response.get_info(Some("url")))
    );
}

#[test]
fn testMultipleBaseUrisAsOptions() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("Hit on second uri", code(200))]),
        Some(generic(&[500], 0)),
        1,
        None,
    );

    let client = client
        .with_options(options([(
            "base_uri",
            base_uris(vec![s("http://example.com/a/"), s("http://example.com/b/")]),
        )]))
        .unwrap();

    let response = request(&client, "GET", "foo-bar", PhpArray::new());

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        "http://example.com/b/foo-bar",
        text(&response.get_info(Some("url")))
    );
}

#[test]
fn testWithOptionsKeepsTheBaseUrisOfTheOriginalClient() {
    let client = RetryableHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        Some(generic(&[500], 0)),
        1,
        None,
    );
    let client = client
        .with_options(options([(
            "base_uri",
            base_uris(vec![s("http://example.com/a/"), s("http://example.com/b/")]),
        )]))
        .unwrap();

    let url = |client: &RetryableHttpClient<MockHttpClient>| {
        text(&request(client, "GET", "foo-bar", PhpArray::new()).get_info(Some("url")))
    };

    let clone = client
        .with_options(options([("base_uri", s("http://example.com/c/"))]))
        .unwrap();

    assert_eq!("http://example.com/c/foo-bar", url(&clone));
    assert_eq!("http://example.com/a/foo-bar", url(&client));

    let clone = client
        .with_options(options([(
            "base_uri",
            base_uris(vec![s("http://example.com/d/"), s("http://example.com/e/")]),
        )]))
        .unwrap();

    assert_eq!("http://example.com/d/foo-bar", url(&clone));
    assert_eq!("http://example.com/a/foo-bar", url(&client));
}

fn nested_base_uris() -> Value {
    base_uris(vec![
        s("http://example.com/a/"),
        Value::Array(list([
            s("http://example.com/b/"),
            s("http://example.com/c/"),
        ])),
        s("http://example.com/d/"),
    ])
}

#[test]
fn testRetryWithMultipleBaseUrisShufflesNestedArray() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("Hit on second uri", code(200))]),
        Some(generic(&[500], 0)),
        1,
        None,
    );

    let response = request(
        &client,
        "GET",
        "foo-bar",
        options([("base_uri", nested_base_uris())]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    let url = text(&response.get_info(Some("url")));
    assert!(
        [
            "http://example.com/b/foo-bar",
            "http://example.com/c/foo-bar"
        ]
        .contains(&url.as_str()),
        "{url}"
    );
}

#[test]
fn testRetryWithMultipleBaseUrisPreservesNonNestedOrder() {
    let client = RetryableHttpClient::new(
        mock(vec![
            ("", code(500)),
            ("", code(500)),
            ("", code(500)),
            ("Hit on second uri", code(200)),
        ]),
        Some(generic(&[500], 0)),
        3,
        None,
    );

    let response = request(
        &client,
        "GET",
        "foo-bar",
        options([("base_uri", nested_base_uris())]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        "http://example.com/d/foo-bar",
        text(&response.get_info(Some("url")))
    );
}

#[test]
fn testMaxRetriesOption() {
    let client = RetryableHttpClient::new(
        mock(vec![("", code(500)), ("", code(502)), ("", code(200))]),
        Some(generic(&[500, 502], 0)),
        3,
        None,
    );

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        options([("max_retries", Value::Int(1))]),
    );

    assert_eq!(
        502,
        response
            .get_status_code()
            .unwrap_or_else(|e| { panic!("{e:?}") })
    );
}

#[test]
fn testMaxRetriesWithOptions() {
    let client = RetryableHttpClient::new(
        mock(vec![
            ("", code(500)),
            ("", code(502)),
            ("", code(504)),
            ("", code(200)),
        ]),
        Some(generic(&[500, 502, 504], 0)),
        3,
        None,
    );

    let client = client
        .with_options(options([("max_retries", Value::Int(2))]))
        .unwrap();

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    assert_eq!(
        504,
        response
            .get_status_code()
            .unwrap_or_else(|e| { panic!("{e:?}") })
    );
}

#[test]
fn testRetryOnTimeoutWithAsyncDecorator() {
    let _guard = set_up();
    let client = HttpClient::create(PhpArray::new(), 6, 50).unwrap();

    TestHttpServer::start(8057).unwrap();

    let (is_called, strategy) = called_strategy();
    let client = RetryableHttpClient::new(client, Some(strategy), 3, None);
    let client = PlainAsyncDecorator::new(client);

    timeout_request(&client);

    assert!(
        is_called.load(Ordering::SeqCst),
        "The HTTP retry strategy should be called"
    );
}

#[test]
fn testRetryOnErrorWithAsyncDecorator() {
    let client = mock(vec![("", code(500)), ("OK", code(200))]);

    let client = RetryableHttpClient::new(client, Some(generic(&[500], 0)), 1, None);
    let client = PlainAsyncDecorator::new(client);

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!("OK", response.get_content(true).unwrap().to_string());
}

#[test]
fn testRetryOnTimeoutWithMultipleAsyncDecorators() {
    let _guard = set_up();
    let client = HttpClient::create(PhpArray::new(), 6, 50).unwrap();

    TestHttpServer::start(8057).unwrap();

    let (is_called, strategy) = called_strategy();

    let client = RetryableHttpClient::new(client, Some(strategy), 3, None);

    // Two nested async decorators without passthru around the RetryableHttpClient
    let client = PlainAsyncDecorator::new(client);
    let client = PlainAsyncDecorator::new(client);

    timeout_request(&client);

    assert!(
        is_called.load(Ordering::SeqCst),
        "The HTTP retry strategy should be called with multiple decorators"
    );
}

#[test]
fn testRetryActuallyRetriesWithAsyncDecorator() {
    let _guard = set_up();
    let client = HttpClient::create(PhpArray::new(), 6, 50).unwrap();

    TestHttpServer::start(8057).unwrap();

    let retry_count = Arc::new(AtomicI64::new(0));
    let count = Arc::clone(&retry_count);
    let strategy = Anonymous::implementing(move |_, _, _| {
        let retry_count = count.fetch_add(1, Ordering::SeqCst) + 1;

        Some(retry_count < 2)
    });

    let client = RetryableHttpClient::new(client, Some(strategy), 2, None);
    let client = PlainAsyncDecorator::new(client);

    timeout_request(&client);

    assert_eq!(
        2,
        retry_count.load(Ordering::SeqCst),
        "The request should have been retried once"
    );
}

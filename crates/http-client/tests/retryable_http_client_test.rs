//! Port of Symfony\Component\HttpClient\Tests\RetryableHttpClientTest.php.
//!
//! Upstream's anonymous strategies are [`Anonymous`] values: a
//! `shouldRetry()` closure over a `GenericRetryStrategy` (or a delay of 0
//! for the ones that only implement the interface). Its anonymous
//! `AsyncDecoratorTrait` clients are [`PlainAsyncDecorator`].
//!
//! Upstream: symfony/http-client Tests/RetryableHttpClientTest.php

use std::io::{Cursor, Read as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::stream::{
    CustomStream, Resource, feof, stream_get_contents,
};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, clock, php_array};
use php2rs_rustfony_http_client::http_client_trait::BodyCallback;
use php2rs_rustfony_http_client::response::{AsyncContext, AsyncResponse};
use php2rs_rustfony_http_client::retry::generic_retry_strategy::default_retry_status_codes;
use php2rs_rustfony_http_client::retry::{GenericRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_http_client::shared::ResponseValue;
use php2rs_rustfony_http_client::{
    CurlHttpClient, Exception, FactoryItem, HttpClient, HttpClientInterface, MockHttpClient,
    MockResponse, NativeHttpClient, NoPrivateNetworkHttpClient, Response, ResponseFactory,
    ResponseStream, RetryableHttpClient, async_decorator_trait,
};
use psr_log::LoggerInterface;
use rstest::rstest;
use symfony_http_client_contracts::test::test_http_server::TestHttpServer;

use crate::http_client_test_case::{closure, expect_exception, options, request, set_up, text};
use crate::php::{assoc, list, php_temp, s};
use crate::recorder::{Log, recorder};
use crate::shutdown_clients::client_forwards_the_shutdown_flag;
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

/// `readBody($body)`.
fn read_body(options: &PhpArray) -> String {
    let body = match options.get(&"body".into()) {
        Some(Value::Resource(body)) => stream_get_contents(body, None, -1)
            .unwrap()
            .unwrap()
            .as_bytes()
            .to_vec(),
        Some(Value::Object(body)) => {
            let body = body.downcast_ref::<BodyCallback>().expect("a closure");
            let mut data = Vec::new();
            loop {
                let chunk = body.read(16372).unwrap();
                if chunk.is_empty() {
                    break data;
                }
                data.extend(chunk);
            }
        }
        body => text(body.expect("a body")).into_bytes(),
    };
    String::from_utf8(body).unwrap()
}

/// The client of the tests that send a body again: it retries once on 503,
/// which the first response has; and `$sentBodies`.
fn body_client() -> (Log<String>, RetryableHttpClient<MockHttpClient>) {
    let (sent_bodies, client) = recorder(
        |_, options| read_body(options),
        |number, _, _| MockResponse::new("", code(if number == 1 { 503 } else { 200 })),
    );
    let client = RetryableHttpClient::new(client, Some(generic(&[503], 0)), 1, None);
    (sent_bodies, client)
}

/// `$client->request($method, 'http://example.com/', ['body' =>
/// $body])->getStatusCode()`.
fn send_body<C: HttpClientInterface>(client: &C, method: &str, body: impl Into<Value>) -> i64 {
    let body: Value = body.into();
    request(
        client,
        method,
        "http://example.com/",
        php_array!["body" => body],
    )
    .get_status_code()
    .unwrap()
}

/// `static function () use (&$chunks) { return array_shift($chunks) ?? '';
/// }`, which is also what a started generator is.
fn chunks<const N: usize>(chunks: [&'static str; N]) -> Value {
    BodyCallback::object(array_shift(chunks))
}

fn array_shift<const N: usize>(
    chunks: [&'static str; N],
) -> impl FnMut(usize) -> Result<Vec<u8>, Exception> + Send + 'static {
    let mut chunks = chunks.into_iter();
    move |_| Ok(chunks.next().unwrap_or_default().as_bytes().to_vec())
}

/// The other end of `stream_socket_pair()` after `$data` is written and the
/// writer closed: a stream that is not seekable.
pub struct SocketEnd(Cursor<Vec<u8>>);

impl SocketEnd {
    pub fn with(data: &str) -> Value {
        Value::Resource(Resource::custom(Self(Cursor::new(data.into()))))
    }
}

impl CustomStream for SocketEnd {
    fn read(&mut self, length: usize) -> Result<Option<Vec<u8>>, Thrown> {
        self.contents(Some(length))
    }

    fn write(&mut self, _data: &[u8]) -> Result<Option<i64>, Thrown> {
        Ok(None)
    }

    fn eof(&mut self) -> Result<bool, Thrown> {
        Ok(self.0.position() >= self.0.get_ref().len() as u64)
    }

    fn tell(&mut self) -> Option<i64> {
        i64::try_from(self.0.position()).ok()
    }

    fn seek(&mut self, _offset: i64, _whence: i64) -> Result<i64, Thrown> {
        Ok(-1)
    }

    fn contents(&mut self, length: Option<usize>) -> Result<Option<Vec<u8>>, Thrown> {
        let mut data = Vec::new();
        let length = length.map_or(u64::MAX, |length| length as u64);
        self.0.by_ref().take(length).read_to_end(&mut data).unwrap();
        Ok(Some(data))
    }

    fn meta_data(&mut self) -> PhpArray {
        php_array!["stream_type" => "tcp_socket/ssl", "mode" => "r+", "seekable" => false]
    }

    fn stat(&mut self) -> Result<Option<PhpArray>, Thrown> {
        Ok(None)
    }
}

#[test]
fn testRetrySendsTheStreamBodyAgain() {
    let (sent_bodies, client) = body_client();
    let body = Value::Resource(php_temp("skipped payload", 8));

    assert_eq!(200, send_body(&client, "PUT", body));
    assert_eq!(vec!["payload", "payload"], *sent_bodies.lock().unwrap());
}

/// The second of two multipart bodies has the file.
#[track_caller]
fn assert_file_sent_twice(sent_bodies: &Log<String>) {
    let sent_bodies = sent_bodies.lock().unwrap();
    assert_eq!(2, sent_bodies.len());
    assert!(sent_bodies[1].contains("\r\n\r\npayload\r\n"));
}

#[test]
fn testRetrySendsTheStreamsOfAMultipartBodyAgain() {
    let (sent_bodies, client) = body_client();
    let file = Value::Resource(php_temp("payload", 0));
    let body = php_array!["form" => php_array!["file" => file]];

    assert_eq!(200, send_body(&client, "POST", body));
    assert_file_sent_twice(&sent_bodies);
}

#[test]
fn testRetrySendsTheStreamsNestedInObjectsAgain() {
    let (sent_bodies, client) = body_client();
    let file = Value::Resource(php_temp("payload", 0));
    let form = StdClass::object(php_array!["file" => file]);

    assert_eq!(200, send_body(&client, "POST", php_array!["form" => form]));
    assert_file_sent_twice(&sent_bodies);
}

#[rstest]
#[case::buffered(true)]
#[case::not_buffered(false)]
fn testRetrySendsAResponseUsedAsBodyPartAgainOnlyWhenItIsBuffered(#[case] buffer: bool) {
    let part = request(
        &mock(vec![("payload", PhpArray::new())]),
        "GET",
        "http://example.com/file.txt",
        php_array!["buffer" => buffer],
    );
    let (sent_bodies, client) = body_client();
    let body = php_array!["file" => Value::new_object(ResponseValue(part))];

    let expected = if buffer { 200 } else { 503 };
    assert_eq!(expected, send_body(&client, "POST", body));
    let sent_bodies = sent_bodies.lock().unwrap();
    assert_eq!(if buffer { 2 } else { 1 }, sent_bodies.len());
    for body in sent_bodies.iter() {
        assert!(body.contains("\r\n\r\npayload\r\n"));
    }
}

/// A generator closure and an `ArrayIterator` are both a
/// [`BodyCallback::generator`].
#[test]
fn testRetrySendsTheBodiesThatAreBuiltForEachRequestAgain() {
    let (sent_bodies, client) = body_client();
    let body = BodyCallback::generator(|| array_shift(["pay", "load"]));

    assert_eq!(200, send_body(&client, "PUT", body));
    assert_eq!(vec!["payload", "payload"], *sent_bodies.lock().unwrap());
}

/// A generator and a closure are both a [`BodyCallback`].
#[test]
fn testNoRetryWhenTheBodyCannotBeSentAgain() {
    let (sent_bodies, client) = body_client();

    assert_eq!(503, send_body(&client, "PUT", chunks(["pay", "load"])));
    assert_eq!(vec!["payload"], *sent_bodies.lock().unwrap());
}

fn foo_posted() -> PhpArray {
    php_array!["foo" => "0123456789", "REQUEST_METHOD" => "POST"]
}

#[test]
fn testRetrySendsTheStreamBodyAgainWithCurl() {
    let _guard = set_up();
    let file = php2rs_compatibility_tools::value::stream::tmpfile().unwrap();
    php2rs_compatibility_tools::value::stream::fwrite(&file, b"foo=0123456789").unwrap();
    php2rs_compatibility_tools::value::stream::rewind(&file).unwrap();

    for (body_type, body) in [
        ("file", file),
        ("php://temp", php_temp("foo=0123456789", 0)),
    ] {
        // Retrying on 200 makes the test server receive the body twice
        let client = RetryableHttpClient::new(
            CurlHttpClient::default_client(),
            Some(generic(&[200], 0)),
            1,
            None,
        );
        let options = php_array!["body" => Value::Resource(body)];
        let response = request(&client, "POST", "http://localhost:8057/post", options);

        assert_eq!(
            foo_posted(),
            response.to_array(true).unwrap(),
            "{body_type}"
        );
        assert_eq!(
            Value::Int(1),
            response.get_info(Some("retry_count")),
            "{body_type}"
        );
    }
}

#[rstest]
#[case::generator_or_closure(chunks(["foo=", "0123456789"]))]
#[case::stream_that_is_not_seekable(SocketEnd::with("foo=0123456789"))]
fn testRetrySendsTheBodyWhenTheFirstAttemptFailedBeforeReadingIt(#[case] body: Value) {
    let _guard = set_up();
    let client = RetryableHttpClient::new(
        CurlHttpClient::default_client(),
        Some(generic(&[], 0)),
        1,
        None,
    );
    let base_uris = php_array!["http://does.not.exists/", "http://localhost:8057/"];
    let options = php_array!["base_uri" => base_uris, "body" => body];
    let response = request(&client, "POST", "post", options);

    assert_eq!(foo_posted(), response.to_array(true).unwrap());
}

#[test]
fn testNoRetryWhenTheStreamBodyIsNotSeekable() {
    let (sent_bodies, client) = body_client();

    assert_eq!(503, send_body(&client, "PUT", SocketEnd::with("payload")));
    assert_eq!(vec!["payload"], *sent_bodies.lock().unwrap());
}

fn retry_after(value: &str) -> PhpArray {
    php_array!["http_code" => 503, "response_headers" => php_array!["Retry-After" => value]]
}

#[rstest]
#[case::delay_exceeding_the_integer_range_in_milliseconds("9223372036854775807", i64::MAX)]
#[case::delay_of_2_63_milliseconds("9223372036854776", i64::MAX)]
#[case::negative_delay("-1", 100)]
#[case::http_date_in_the_past("Thu, 01 Jan 1970 00:00:00 GMT", 0)]
#[case::not_an_http_date("yesterday", 100)]
#[case::mismatched_weekday_name("Fri, 01 Jan 1970 00:00:00 GMT", 100)]
fn testRetryAfterHeader(#[case] value: &str, #[case] delay: i64) {
    let mock_client = mock(vec![
        ("", retry_after(value)),
        (
            "",
            php_array!["pause_handler" => closure(|_| Ok(Value::Null))],
        ),
    ]);
    let strategy =
        GenericRetryStrategy::new(default_retry_status_codes(), 100, 1.0, 0, 0.0).unwrap();
    let logger = Arc::new(TestLogger::default());
    let client = RetryableHttpClient::new(
        mock_client,
        Some(Arc::new(strategy)),
        1,
        Some(Arc::clone(&logger) as Arc<dyn psr_log::LoggerInterface>),
    );

    let url = "http://example.com/foo-bar";
    request(&client, "GET", url, PhpArray::new())
        .get_content(true)
        .unwrap();

    assert_eq!(
        vec![format!("Try #1 after {delay}ms, status code: 503")],
        *logger.logs.lock().unwrap()
    );
}

/// `HttpClient::create()`.
fn create() -> impl HttpClientInterface + 'static {
    HttpClient::create(PhpArray::new(), 6, 50).unwrap()
}

#[test]
fn testRetryDelayLongerThanTimeout() {
    let _guard = set_up();
    let client = RetryableHttpClient::new(create(), Some(generic(&[404], 1000)), 1, None);
    let options = php_array!["timeout" => 0.5];
    let response = request(&client, "GET", "http://localhost:8057/404", options);

    let time = Instant::now();
    assert_eq!(404, response.get_status_code().unwrap());
    assert_eq!(Value::Int(1), response.get_info(Some("retry_count")));
    assert!(time.elapsed() >= Duration::from_millis(900));
}

/// The message of the `TransportException` of `$response->getStatusCode()`,
/// and how long it took.
#[track_caller]
fn transport_error(response: &Response) -> (String, Duration) {
    let time = Instant::now();
    let e = expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
    (e.message().to_string(), time.elapsed())
}

#[test]
fn testRetryAfterLongerThanMaxDuration() {
    let _guard = set_up();
    let client = RetryableHttpClient::new(create(), None, 3, None);
    let url = "http://localhost:8057/custom?status=503&headers[]=Retry-After:10";
    let options = php_array!["max_duration" => 1, "timeout" => 0.5];
    let response = request(&client, "GET", url, options);

    let (message, time) = transport_error(&response);
    assert!(
        message.starts_with("Max duration was reached for \"http://localhost:8057/custom"),
        "{message}"
    );
    assert!(time < Duration::from_secs(5));
}

#[test]
fn testMaxDurationCountsAllRetriesAndDelays() {
    let _guard = set_up();
    let client = RetryableHttpClient::new(create(), Some(generic(&[404], 400)), 5, None);
    let options = php_array!["max_duration" => 1];
    let response = request(&client, "GET", "http://localhost:8057/404", options);

    let (message, time) = transport_error(&response);
    assert_eq!(
        "Max duration was reached for \"http://localhost:8057/404\".",
        message
    );
    assert!(matches!(
        response.get_info(Some("retry_count")),
        Value::Int(count) if count < 5
    ));
    assert!(time < Duration::from_millis(1500));
}

#[test]
fn testRetryAfterLongerThanMaxDurationWithMockResponses() {
    let client = RetryableHttpClient::new(
        mock(vec![("", retry_after("3")), ("", code(200))]),
        None,
        1,
        None,
    );

    let time = Instant::now();
    let options = php_array!["max_duration" => 0.5];
    let response = request(&client, "GET", "http://example.com/foo-bar", options);

    let (message, _) = transport_error(&response);
    assert_eq!(
        "Max duration was reached for \"http://example.com/foo-bar\".",
        message
    );
    assert!(time.elapsed() >= Duration::from_millis(400));
    assert!(time.elapsed() < Duration::from_secs(2));
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    client_forwards_the_shutdown_flag(|inner| RetryableHttpClient::new(inner, None, 3, None));
}

/// Upstream records the calls of `time_nanosleep()`; the mocked clock moves
/// by the pause here.
#[test]
fn testLongRetryAfterWithoutPauseHandler() {
    let _clock = clock::mock_at(1_000_000.0);
    let client = RetryableHttpClient::new(
        mock(vec![
            (
                "",
                php_array![
                    "http_code" => 503,
                    "response_headers" => php_array!["Retry-After: 4295"],
                ],
            ),
            ("ok", PhpArray::new()),
        ]),
        None,
        3,
        None,
    );

    let response = request(&client, "GET", "https://example.com", PhpArray::new());
    assert_eq!("ok", response.get_content(true).unwrap().to_string());
    let pause = clock::microtime() - 1_000_000.0;
    assert!((pause - 4295.0).abs() < 1.0, "{pause}");
}

#[test]
fn testRetryRewindsTheDefaultBody() {
    let (sent_bodies, client) = body_client();
    let body = Value::Resource(php_temp("payload", 0));
    let client = client.with_options(php_array!["body" => body]).unwrap();

    let response = request(&client, "PUT", "http://example.com/", PhpArray::new());
    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(vec!["payload", "payload"], *sent_bodies.lock().unwrap());
}

/// Upstream passes the stream by reference; a [`Value`] has none, and the
/// caller keeps the stream.
#[test]
fn testRetryPreservesMultipartStreamsPassedByReference() {
    let (sent_bodies, client) = body_client();
    let file = Value::Resource(php_temp("payload", 0));
    let form = php_array!["file" => file.clone()];

    assert_eq!(200, send_body(&client, "POST", php_array!["form" => form]));
    let Value::Resource(file) = &file else {
        unreachable!("a stream")
    };
    assert!(feof(file).is_ok(), "the stream stays open");
    let sent_bodies = sent_bodies.lock().unwrap();
    assert_eq!(2, sent_bodies.len());
    for body in sent_bodies.iter() {
        assert!(body.contains("\r\n\r\npayload\r\n"), "{body}");
    }
}

/// `new RetryableHttpClient($client, $strategy, 2, $logger)`.
fn retry<C: HttpClientInterface + 'static>(
    client: C,
    logger: &Arc<TestLogger>,
) -> RetryableHttpClient<C> {
    let strategy = GenericRetryStrategy::with_codes(default_retry_status_codes(), 0).unwrap();
    let logger = Arc::clone(logger) as Arc<dyn LoggerInterface>;
    RetryableHttpClient::new(client, Some(Arc::new(strategy)), 2, Some(logger))
}

/// The blocked request is an error, and no retry is logged.
#[track_caller]
fn assert_blocked<C: HttpClientInterface>(
    client: &C,
    (method, url): (&str, &str),
    options: PhpArray,
    message: &str,
    logger: &TestLogger,
) {
    let result = client
        .request(method, url.as_bytes(), options)
        .and_then(|response| response.get_headers(true));
    let error = expect_exception(result, TRANSPORT_EXCEPTION);
    assert_eq!(message, error.message().to_string());
    assert!(logger.logs.lock().unwrap().is_empty());
}

#[test]
fn testBlockedHostIsNotRetried() {
    let logger = Arc::new(TestLogger::default());
    let request = ("POST", "http://localhost:8057/post");
    let message = "Host \"localhost\" is blocked for \"http://localhost:8057/post\".";
    let body = || php_array!["body" => "foo"];
    let native = NativeHttpClient::default_client;

    let outside = retry(
        NoPrivateNetworkHttpClient::new(native(), None, &[]),
        &logger,
    );
    assert_blocked(&outside, request, body(), message, &logger);
    let inside = NoPrivateNetworkHttpClient::new(retry(native(), &logger), None, &[]);
    assert_blocked(&inside, request, body(), message, &logger);
}

#[test]
fn testBlockedRedirectTargetIsNotRetried() {
    fn check<C: HttpClientInterface + 'static>(transport: impl Fn() -> C) {
        let logger = Arc::new(TestLogger::default());
        let subnets: Option<&[&str]> = Some(&["127.0.0.2/32"]);
        let request = (
            "GET",
            "http://127.0.0.1:8057/302?location=http://127.0.0.2:8057/",
        );
        let message = "Host \"127.0.0.2\" is blocked for \"http://127.0.0.2:8057/\".";

        let outside = NoPrivateNetworkHttpClient::new(transport(), subnets, &[]);
        let outside = retry(outside, &logger);
        assert_blocked(&outside, request, PhpArray::new(), message, &logger);
        let inside = retry(transport(), &logger);
        let inside = NoPrivateNetworkHttpClient::new(inside, subnets, &[]);
        assert_blocked(&inside, request, PhpArray::new(), message, &logger);
    }

    let _guard = set_up();
    check(NativeHttpClient::default_client);
    check(CurlHttpClient::default_client);
}

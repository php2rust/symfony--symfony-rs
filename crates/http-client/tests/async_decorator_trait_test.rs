//! The tests of AsyncDecoratorTraitTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f: `NativeHttpClientTest`'s
//! tests run through a decorator that uses `AsyncDecoratorTrait` (each
//! response an `AsyncResponse` with a chunk passthru that yields every
//! chunk), and the class's own tests of chunk passthrus.
//!
//! Upstream's passthrus are PHP generators; here they are [`Generator`]
//! bodies with the same steps. Upstream skips
//! `testHandleIsRemovedOnException` (the decorator caches no handles), the
//! backpressure tests (they need a transport client) and what
//! `NativeHttpClientTest` skips (n/a in the parity manifest).
//!
//! Upstream: symfony/http-client Tests/AsyncDecoratorTraitTest.php

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_http_client::internal::generator::Generator;
use php2rs_rustfony_http_client::native_http_client::with_mocked_hosts;
use php2rs_rustfony_http_client::response::{AsyncContext, AsyncResponse, ChunkIter, Passthru};
use php2rs_rustfony_http_client::{
    Chunk, CurlHttpClient, Exception, HttpClientInterface, NativeHttpClient, Response,
    ResponseStream, RetryableHttpClient, async_decorator_trait,
};
use rstest::rstest;
use symfony_http_client_contracts::test::test_http_server::TestHttpServer;

use crate::http_client_test_case::{self as case, Harness, closure, expect_exception, set_up};
use crate::php::{assoc, s};
use crate::test_logger::TestLogger;
use crate::{component_http_client_test_case as own, native_http_client_test as native};

/// The anonymous class of `getHttpClient()`: an `AsyncDecoratorTrait`
/// decorator whose responses are `AsyncResponse`s with a chunk filter.
pub struct AsyncDecorator<C> {
    client: Arc<C>,
    chunk_filter: Option<Passthru>,
}

const CLASS: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface@anonymous";

impl<C: HttpClientInterface + 'static> AsyncDecorator<C> {
    pub fn new(client: C, chunk_filter: Option<Passthru>) -> Self {
        Self {
            client: Arc::new(client),
            chunk_filter,
        }
    }
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for AsyncDecorator<C> {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        Ok(AsyncResponse::new(
            Arc::clone(&self.client) as Arc<dyn HttpClientInterface>,
            method,
            url,
            options,
            self.chunk_filter.clone(),
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, CLASS)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self, Exception> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options)?),
            chunk_filter: self.chunk_filter.clone(),
        })
    }

    fn reset(&self) {
        self.client.reset();
    }
}

/// A passthru from a function that returns the chunks to yield, built
/// when the passthru is called (for upstream's filters that only yield).
fn passthru(
    f: impl Fn(Chunk, AsyncContext) -> Result<Option<ChunkIter>, Exception> + Send + Sync + 'static,
) -> Passthru {
    Arc::new(f)
}

/// `static function (ChunkInterface $chunk, AsyncContext $context) { yield $chunk; }`.
fn yield_chunk() -> Passthru {
    passthru(|chunk, _| {
        Ok(Some(Box::new(Generator::new(move |co| async move {
            co.yield_(chunk).await;
            Ok(())
        }))))
    })
}

fn get_http_client(chunk_filter: Option<Passthru>) -> AsyncDecorator<NativeHttpClient> {
    AsyncDecorator::new(
        NativeHttpClient::default_client(),
        Some(chunk_filter.unwrap_or_else(yield_chunk)),
    )
}

struct Async;

impl Harness for Async {
    type Client = AsyncDecorator<NativeHttpClient>;

    fn get_http_client(_test_case: &str) -> Self::Client {
        get_http_client(None)
    }

    fn destruct(response: Response) -> Result<(), Exception> {
        let response: Arc<AsyncResponse> = response
            .into_any()
            .downcast()
            .unwrap_or_else(|_| panic!("an AsyncResponse"));
        response.do_destruct()
    }

    fn reset(client: &Self::Client) {
        client.reset();
    }

    fn client_state(_client: &Self::Client) -> (usize, usize) {
        unreachable!("upstream skips testHandleIsRemovedOnException for this client")
    }
}

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";
const CLIENT_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\ClientExceptionInterface";
const TRANSPORT_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

fn request(
    client: &impl HttpClientInterface,
    method: &str,
    url: &str,
    options: PhpArray,
) -> Response {
    client
        .request(method, url.as_bytes(), options)
        .expect("request() succeeds")
}

fn last_chunk(client: &impl HttpClientInterface, response: &Response) -> Option<Chunk> {
    let mut last = None;
    for item in client.stream(vec![Arc::clone(response)], None) {
        last = Some(item.unwrap().1);
    }
    last
}

fn text(bytes: &PhpString) -> String {
    String::from_utf8_lossy(bytes.as_bytes()).into_owned()
}

#[test]
fn testIPv6Resolve() {
    let _guard = set_up();
    if !case::ipv6_loopback() {
        return;
    }
    TestHttpServer::start(-8087).unwrap();

    with_mocked_hosts(HashMap::from([(
        "symfony.com".to_owned(),
        vec!["::1".parse().unwrap()],
    )]));

    let client = Async::get_http_client("testIPv6Resolve");
    let response = request(&client, "GET", "http://symfony.com:8087/", PhpArray::new());

    let status = response.get_status_code();

    with_mocked_hosts(HashMap::new());
    assert_eq!(200, status.unwrap());
}

#[test]
fn testRetry404() {
    let _guard = set_up();
    let client = get_http_client(Some(passthru(|chunk, context| {
        assert!(chunk.is_first().unwrap());
        assert_eq!(404, context.get_status_code());
        context.get_response().cancel();
        context.replace_request("GET", b"http://localhost:8057/", PhpArray::new())?;
        context.passthru(None);
        Ok(None)
    })));

    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());

    let chunk = last_chunk(&client, &response).unwrap();
    assert!(chunk.is_last().unwrap());
    assert_eq!(200, response.get_status_code().unwrap());
}

#[test]
fn testRetry404WithThrow() {
    let _guard = set_up();
    let client = get_http_client(Some(passthru(|chunk, context| {
        assert!(chunk.is_first().unwrap());
        assert_eq!(404, context.get_status_code());
        context.get_response().cancel();
        context.replace_request("GET", b"http://localhost:8057/404", PhpArray::new())?;
        context.passthru(None);
        Ok(None)
    })));

    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());

    expect_exception(response.get_content(true), CLIENT_INTERFACE);
}

#[test]
fn testRetryTransportError() {
    let _guard = set_up();
    let client = get_http_client(Some(passthru(|chunk, context| {
        let checked = chunk.is_first().map(|first| {
            if first {
                assert_eq!(200, context.get_status_code());
            }
        });
        if let Err(e) = checked {
            assert!(e.is_a(TRANSPORT_INTERFACE));
            context.get_response().cancel();
            context.replace_request("GET", b"http://localhost:8057/", PhpArray::new())?;
            context.passthru(None);
        }
        Ok(None)
    })));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/chunked-broken",
        PhpArray::new(),
    );

    assert_eq!(200, response.get_status_code().unwrap());
}

#[test]
fn testJsonTransclusion() {
    let _guard = set_up();
    let client = get_http_client(Some(passthru(|chunk, context| {
        Ok(Some(Box::new(Generator::new(move |co| async move {
            let content = chunk.get_content()?;
            if content.as_bytes().is_empty() {
                co.yield_(chunk).await;

                return Ok(());
            }

            assert_eq!(
                r#"{"documents":[{"id":"\/json\/1"},{"id":"\/json\/2"},{"id":"\/json\/3"}]}"#,
                text(&content)
            );

            // preg_split('{\{"id":"\\\/json\\\/(\d)"\}}', $content, -1, PREG_SPLIT_DELIM_CAPTURE)
            let content = text(&content);
            let mut pieces: Vec<String> = Vec::new();
            let mut rest = content.as_str();
            while let Some(i) = rest.find(r#"{"id":"\/json\/"#) {
                pieces.push(rest[..i].to_owned());
                let after = &rest[i + r#"{"id":"\/json\/"#.len()..];
                pieces.push(after[..1].to_owned());
                rest = &after[1 + r#""}"#.len()..];
            }
            pieces.push(rest.to_owned());

            let mut steps: Vec<Step> = pieces.into_iter().map(Step::Text).collect();
            // $steps[7]: a new last key.
            steps.push(Step::Response(context.get_response()));
            steps[1] = Step::Response(context.replace_request(
                "GET",
                b"http://localhost:8057/json/1",
                PhpArray::new(),
            )?);
            steps[3] = Step::Response(context.replace_request(
                "GET",
                b"http://localhost:8057/json/2",
                PhpArray::new(),
            )?);
            steps[5] = Step::Response(context.replace_request(
                "GET",
                b"http://localhost:8057/json/3",
                PhpArray::new(),
            )?);
            let steps = Arc::new(Mutex::new(steps));
            let shift_text = |steps: &Mutex<Vec<Step>>| match shift(steps) {
                Step::Text(text) => text,
                Step::Response(_) => panic!("a text step"),
            };
            let shift_response = |steps: &Mutex<Vec<Step>>| match shift(steps) {
                Step::Response(response) => response,
                Step::Text(_) => panic!("a response step"),
            };

            co.yield_(context.create_chunk(shift_text(&steps))).await;

            context.replace_response(shift_response(&steps));
            let steps = Arc::clone(&steps);
            context.passthru(Some(passthru(move |chunk, context| {
                let steps = Arc::clone(&steps);
                Ok(Some(Box::new(Generator::new(move |co| async move {
                    if chunk.is_first()? {
                        return Ok(());
                    }

                    let mut chunk = chunk;
                    let more = !steps
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .is_empty();
                    if more && chunk.is_last()? {
                        chunk = context.create_chunk(shift_text(&steps));
                        context.replace_response(shift_response(&steps));
                    }

                    co.yield_(chunk).await;
                    Ok(())
                }))))
            })));
            Ok(())
        }))))
    })));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/json",
        PhpArray::new(),
    );

    assert_eq!(
        r#"{"documents":[{"title":"\/json\/1"},{"title":"\/json\/2"},{"title":"\/json\/3"}]}"#,
        text(&response.get_content(true).unwrap())
    );
}

/// A `$steps` entry of `testJsonTransclusion()`.
enum Step {
    Text(String),
    Response(Response),
}

/// `array_shift($steps)`.
fn shift(steps: &Mutex<Vec<Step>>) -> Step {
    steps
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(0)
}

/// The anonymous class of `testPreflightRequest()`: it sends a GET first,
/// whose passthru replaces it with the real request.
struct Preflight(Arc<NativeHttpClient>);

impl HttpClientInterface for Preflight {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        let (method, url, request_options) = (method.to_owned(), url.to_vec(), options.clone());
        let chunk_filter = passthru(move |_chunk, context| {
            context.replace_request(&method, &url, request_options.clone())?;
            context.passthru(None);
            Ok(None)
        });

        Ok(AsyncResponse::new(
            Arc::clone(&self.0) as Arc<dyn HttpClientInterface>,
            "GET",
            b"http://localhost:8057",
            options,
            Some(chunk_filter),
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, CLASS)
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self, Exception> {
        Ok(Self(Arc::clone(&self.0)))
    }
}

#[test]
fn testPreflightRequest() {
    let _guard = set_up();
    let client = Preflight(Arc::new(NativeHttpClient::default_client()));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/json",
        PhpArray::new(),
    );

    assert_eq!(
        r#"{"documents":[{"id":"\/json\/1"},{"id":"\/json\/2"},{"id":"\/json\/3"}]}"#,
        text(&response.get_content(true).unwrap())
    );
    let Value::Array(previous) = response.get_info(Some("previous_info")) else {
        panic!("previous_info is an array");
    };
    let Some(Value::Array(first)) = previous.values().next() else {
        panic!("previous_info[0] is an array");
    };
    assert_eq!(
        "http://localhost:8057/",
        text(&crate::php::at(first, "url").to_php_string().unwrap())
    );
}

#[test]
fn testProcessingHappensOnce() {
    let _guard = set_up();
    let last_chunks = Arc::new(AtomicI64::new(0));
    let counted = Arc::clone(&last_chunks);
    let client = get_http_client(Some(passthru(move |chunk, _context| {
        let counted = Arc::clone(&counted);
        Ok(Some(Box::new(Generator::new(move |co| async move {
            counted.fetch_add(i64::from(chunk.is_last()?), Ordering::SeqCst);

            co.yield_(chunk).await;
            Ok(())
        }))))
    })));

    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());

    let chunk = last_chunk(&client, &response).unwrap();
    assert!(chunk.is_last().unwrap());
    assert_eq!(1, last_chunks.load(Ordering::SeqCst));

    let chunk = last_chunk(&client, &response).unwrap();
    assert!(chunk.is_last().unwrap());
    assert_eq!(1, last_chunks.load(Ordering::SeqCst));
}

#[test]
fn testLastChunkIsYieldOnHttpExceptionAtDestructTime() {
    let _guard = set_up();
    let last: Arc<Mutex<Option<Chunk>>> = Arc::default();
    let seen = Arc::clone(&last);
    let client = get_http_client(Some(passthru(move |chunk, _context| {
        let seen = Arc::clone(&seen);
        Ok(Some(Box::new(Generator::new(move |co| async move {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&chunk));

            co.yield_(chunk).await;
            Ok(())
        }))))
    })));

    // The response is a temporary: PHP destroys it, and its destructor
    // throws, in the statement that makes it.
    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());
    expect_exception(Async::destruct(response), CLIENT_INTERFACE);

    let last = last.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert!(last.unwrap().is_last().unwrap());
}

#[test]
fn testBufferPurePassthru() {
    let _guard = set_up();
    let client = get_http_client(Some(passthru(|chunk, context| {
        Ok(Some(Box::new(Generator::new(move |co| async move {
            context.passthru(None);

            co.yield_(chunk).await;
            Ok(())
        }))))
    })));

    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());

    assert!(text(&response.get_content(true).unwrap()).contains("SERVER_PROTOCOL"));
    assert!(text(&response.get_content(true).unwrap()).contains("HTTP_HOST"));

    let client = AsyncDecorator::new(NativeHttpClient::default_client(), None);

    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());

    assert!(text(&response.get_content(true).unwrap()).contains("SERVER_PROTOCOL"));
    assert!(text(&response.get_content(true).unwrap()).contains("HTTP_HOST"));
}

#[test]
fn testRetryTimeout() {
    let _guard = set_up();
    let cpt = Arc::new(AtomicUsize::new(0));
    let client = get_http_client(Some(passthru(move |chunk, context| {
        let cpt = Arc::clone(&cpt);
        Ok(Some(Box::new(Generator::new(move |co| async move {
            match chunk.is_timeout() {
                Ok(timeout) => {
                    assert!(timeout);
                    co.yield_(chunk).await;
                }
                Err(e) => {
                    assert!(e.is_a(TRANSPORT_INTERFACE));
                    if cpt.fetch_add(1, Ordering::SeqCst) < 3 {
                        context.get_response().cancel();
                        context.replace_request(
                            "GET",
                            b"http://localhost:8057/timeout-header",
                            assoc([("timeout", Value::Float(0.1))]),
                        )?;
                    } else {
                        context.passthru(None);
                        context.get_response().cancel();
                        context.replace_request(
                            "GET",
                            b"http://localhost:8057/timeout-header",
                            assoc([("timeout", Value::Int(10))]),
                        )?;
                    }
                }
            }
            Ok(())
        }))))
    })));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-header",
        assoc([("timeout", Value::Float(0.1))]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
}

#[test]
fn testRecurciveStream() {
    let _guard = set_up();
    let client = AsyncDecorator::new(NativeHttpClient::default_client(), None);

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/json",
        PhpArray::new(),
    );
    let mut content = String::new();
    for item in client.stream(vec![Arc::clone(&response)], None) {
        let (_, chunk) = item.unwrap();
        content.push_str(&text(&chunk.get_content().unwrap()));
        for item in client.stream(vec![Arc::clone(&response)], None) {
            let (_, chunk) = item.unwrap();
            content.push_str(&text(&chunk.get_content().unwrap()));
        }
    }

    assert_eq!(
        r#"{"documents":[{"id":"\/json\/1"},{"id":"\/json\/2"},{"id":"\/json\/3"}]}"#,
        content
    );
}

#[test]
fn testInfoPassToDecorator() {
    let _guard = set_up();
    let last_info: Arc<Mutex<Option<PhpArray>>> = Arc::default();
    let seen = Arc::clone(&last_info);
    let options = assoc([(
        "on_progress",
        closure(move |arguments| {
            if let Some(Value::Array(info)) = arguments.get(2) {
                *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(info.clone());
            }
            Ok(Value::Null)
        }),
    )]);
    let client = get_http_client(Some(passthru(move |_chunk, context| {
        context.set_info("foo", s("test"))?;
        context.get_response().cancel();
        context.replace_request("GET", b"http://localhost:8057/", options.clone())?;
        context.passthru(None);
        Ok(None)
    })));

    request(&client, "GET", "http://localhost:8057", PhpArray::new())
        .get_content(true)
        .unwrap();
    let last_info = last_info
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap();
    assert_eq!(
        "test",
        text(&crate::php::at(&last_info, "foo").to_php_string().unwrap())
    );
    assert!(
        last_info
            .get(&php2rs_compatibility_tools::value::Key::from(
                "previous_info"
            ))
            .is_some()
    );
}

#[test]
fn testMultipleYieldInInitializer() {
    let _guard = set_up();
    let first: Arc<Mutex<Option<Chunk>>> = Arc::default();
    let client = get_http_client(Some(passthru(move |chunk, context| {
        let first = Arc::clone(&first);
        Ok(Some(Box::new(Generator::new(move |co| async move {
            if chunk.is_first()? {
                *first.lock().unwrap_or_else(PoisonError::into_inner) = Some(chunk);

                return Ok(());
            }
            context.passthru(None);
            let first = first.lock().unwrap_or_else(PoisonError::into_inner).clone();
            if let Some(first) = first {
                co.yield_(first).await;
            }
            co.yield_(context.create_chunk("injectedFoo")).await;
            co.yield_(chunk).await;
            Ok(())
        }))))
    })));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/404",
        assoc([("timeout", Value::Float(0.1))]),
    );

    assert_eq!(404, response.get_status_code().unwrap());
    assert!(text(&response.get_content(false).unwrap()).contains("injectedFoo"));
}

/// The anonymous `DecoratorTrait` class of `testConsumingDecoratedClient()`:
/// its `request()` reads the status, which it should not.
struct Consuming(NativeHttpClient);

impl HttpClientInterface for Consuming {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        let response = self.0.request(method, url, options)?;
        response.get_status_code()?; // should  be avoided and breaks compatibility with AsyncDecoratorTrait

        Ok(response)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.0.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self, Exception> {
        Ok(Self(self.0.with_options(options)?))
    }
}

#[test]
fn testConsumingDecoratedClient() {
    let _guard = set_up();
    let client = AsyncDecorator::new(
        Consuming(NativeHttpClient::default_client()),
        Some(yield_chunk()),
    );

    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());

    let e = expect_exception(response.get_status_code(), "LogicException");
    assert_eq!(
        "Instance of \"Symfony\\Component\\HttpClient\\Response\\NativeResponse\" is already consumed and cannot be managed by \"Symfony\\Component\\HttpClient\\Response\\AsyncResponse\". A decorated client should not call any of the response's methods in its \"request()\" method.",
        text(e.message())
    );
}

#[test]
fn testMaxDuration() {
    let _guard = set_up();
    let saw_first = Arc::new(Mutex::new(false));
    let client = get_http_client(Some(passthru(move |chunk, context| {
        let saw_first = Arc::clone(&saw_first);
        Ok(Some(Box::new(Generator::new(move |co| async move {
            let step = (|| -> Result<bool, Exception> {
                let first = chunk.is_first()?;
                let mut saw = saw_first.lock().unwrap_or_else(PoisonError::into_inner);
                if !first || !*saw {
                    *saw = *saw || first;
                    return Ok(true);
                }
                Ok(false)
            })();
            match step {
                Ok(true) => co.yield_(chunk).await,
                Ok(false) => {}
                Err(e) => {
                    assert!(e.is_a(TRANSPORT_INTERFACE));
                    context.get_response().cancel();
                    context.replace_request(
                        "GET",
                        b"http://localhost:8057/timeout-body",
                        assoc([("timeout", Value::Float(0.4))]),
                    )?;
                }
            }
            Ok(())
        }))))
    })));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        assoc([
            ("max_duration", Value::Float(0.75)),
            ("timeout", Value::Float(0.4)),
        ]),
    );

    assert!(
        response
            .get_info(Some("max_duration"))
            .identical(&Value::Float(0.75))
    );

    let e = expect_exception(response.get_content(true), TRANSPORT_EXCEPTION);
    assert_eq!(
        "Max duration was reached for \"http://localhost:8057/timeout-body\".",
        text(e.message())
    );
}
#[test]
fn testRedirects() {
    let _guard = set_up();
    case::testRedirects::<Async>(case::redirect_headers(false));
    case::testRedirects::<Async>(case::redirect_headers(true));
}

#[test]
fn testGetRequest() {
    let _guard = set_up();
    case::testGetRequest::<Async>();
}

#[test]
fn testHeadRequest() {
    let _guard = set_up();
    case::testHeadRequest::<Async>();
}

#[test]
fn testNonBufferedGetRequest() {
    let _guard = set_up();
    case::testNonBufferedGetRequest::<Async>();
}

#[test]
fn testBufferSink() {
    let _guard = set_up();
    case::testBufferSink::<Async>();
}

#[test]
fn testConditionalBuffering() {
    let _guard = set_up();
    case::testConditionalBuffering::<Async>();
}

#[test]
fn testReentrantBufferCallback() {
    let _guard = set_up();
    case::testReentrantBufferCallback::<Async>();
}

#[test]
fn testThrowingBufferCallback() {
    let _guard = set_up();
    case::testThrowingBufferCallback::<Async>();
}

#[test]
fn testUnsupportedOption() {
    let _guard = set_up();
    case::testUnsupportedOption::<Async>();
}

#[test]
fn testHttpVersion() {
    let _guard = set_up();
    case::testHttpVersion::<Async>();
}

#[test]
fn testChunkedEncoding() {
    let _guard = set_up();
    case::testChunkedEncoding::<Async>();
}

#[test]
fn testClientError() {
    let _guard = set_up();
    case::testClientError::<Async>();
}

#[test]
fn testIgnoreErrors() {
    let _guard = set_up();
    case::testIgnoreErrors::<Async>();
}

#[test]
fn testDnsError() {
    let _guard = set_up();
    case::testDnsError::<Async>();
}

#[test]
fn testInlineAuth() {
    let _guard = set_up();
    case::testInlineAuth::<Async>();
}

#[test]
fn testBadRequestBody() {
    let _guard = set_up();
    case::testBadRequestBody::<Async>();
}

#[test]
fn test304() {
    let _guard = set_up();
    case::test304::<Async>();
}

#[test]
fn testInvalidRedirect() {
    let _guard = set_up();
    case::testInvalidRedirect::<Async>();
}

#[test]
fn testRelativeRedirects() {
    let _guard = set_up();
    case::testRelativeRedirects::<Async>();
}

#[test]
fn testRedirect307() {
    let _guard = set_up();
    case::testRedirect307::<Async>();
}

#[test]
fn testMaxRedirects() {
    let _guard = set_up();
    case::testMaxRedirects::<Async>();
}

#[test]
fn testStream() {
    let _guard = set_up();
    case::testStream::<Async>();
}

#[test]
fn testAddToStream() {
    let _guard = set_up();
    case::testAddToStream::<Async>();
}

#[test]
fn testOnProgress() {
    let _guard = set_up();
    case::testOnProgress::<Async>();
}

#[test]
fn testPostJson() {
    let _guard = set_up();
    case::testPostJson::<Async>();
}

#[test]
fn testPostArray() {
    let _guard = set_up();
    case::testPostArray::<Async>();
}

#[test]
fn testPostResource() {
    let _guard = set_up();
    case::testPostResource::<Async>();
}

#[test]
fn testPostCallback() {
    let _guard = set_up();
    case::testPostCallback::<Async>();
}

#[test]
fn testCancel() {
    let _guard = set_up();
    case::testCancel::<Async>();
}

#[test]
fn testInfoOnCanceledResponse() {
    let _guard = set_up();
    case::testInfoOnCanceledResponse::<Async>();
}

#[test]
fn testCancelInStream() {
    let _guard = set_up();
    case::testCancelInStream::<Async>();
}

#[test]
fn testOnProgressCancel() {
    let _guard = set_up();
    case::testOnProgressCancel::<Async>();
}

#[test]
fn testOnProgressError() {
    let _guard = set_up();
    case::testOnProgressError::<Async>();
}

#[test]
fn testResolve() {
    let _guard = set_up();
    case::testResolve::<Async>();
}

#[test]
fn testIdnResolve() {
    let _guard = set_up();
    case::testIdnResolve::<Async>();
}

#[test]
fn testNotATimeout() {
    let _guard = set_up();
    case::testNotATimeout::<Async>();
}

#[test]
fn testTimeoutOnAccess() {
    let _guard = set_up();
    case::testTimeoutOnAccess::<Async>();
}

#[test]
fn testTimeoutIsNotAFatalError() {
    let _guard = set_up();
    case::testTimeoutIsNotAFatalError::<Async>();
}

#[test]
fn testTimeoutOnStream() {
    let _guard = set_up();
    case::testTimeoutOnStream::<Async>();
}

#[test]
fn testUncheckedTimeoutThrows() {
    let _guard = set_up();
    case::testUncheckedTimeoutThrows::<Async>();
}

#[test]
fn testTimeoutWithActiveConcurrentStream() {
    let _guard = set_up();
    case::testTimeoutWithActiveConcurrentStream::<Async>();
}

#[test]
fn testDestruct() {
    let _guard = set_up();
    case::testDestruct::<Async>();
}

#[test]
fn testGetContentAfterDestruct() {
    let _guard = set_up();
    case::testGetContentAfterDestruct::<Async>();
}

#[test]
fn testGetEncodedContentAfterDestruct() {
    let _guard = set_up();
    case::testGetEncodedContentAfterDestruct::<Async>();
}

#[test]
fn testProxy() {
    let _guard = set_up();
    case::testProxy::<Async>();
}

#[test]
fn testNoProxy() {
    let _guard = set_up();
    case::testNoProxy::<Async>();
}

#[test]
fn testAutoEncodingRequest() {
    let _guard = set_up();
    case::testAutoEncodingRequest::<Async>();
}

#[test]
fn testBaseUri() {
    let _guard = set_up();
    case::testBaseUri::<Async>();
}

#[test]
fn testQuery() {
    let _guard = set_up();
    case::testQuery::<Async>();
}

#[test]
fn testInformationalResponse() {
    let _guard = set_up();
    case::testInformationalResponse::<Async>();
}

#[test]
fn testUserlandEncodingRequest() {
    let _guard = set_up();
    case::testUserlandEncodingRequest::<Async>();
}

#[test]
fn testGzipBroken() {
    let _guard = set_up();
    case::testGzipBroken::<Async>();
}

#[test]
fn testMaxConnectDurationInfo() {
    let _guard = set_up();
    case::testMaxConnectDurationInfo::<Async>();
}

#[test]
fn testMaxConnectDuration() {
    let _guard = set_up();
    case::testMaxConnectDuration::<Async>();
}

#[test]
fn testWithOptions() {
    let _guard = set_up();
    case::testWithOptions::<Async>();
}

#[test]
fn testBindToPort() {
    let _guard = set_up();
    case::testBindToPort::<Async>();
}

#[test]
fn testBindToPortV6() {
    let _guard = set_up();
    case::testBindToPortV6::<Async>();
}

#[test]
fn testAcceptHeader() {
    let _guard = set_up();
    own::testAcceptHeader::<Async>();
}

#[test]
fn testStreamYieldsAllResponses() {
    let _guard = set_up();
    own::testStreamYieldsAllResponses::<Async>();
}

#[test]
fn testPause() {
    let _guard = set_up();
    own::testPause::<Async>();
}

#[test]
fn testPauseReplace() {
    let _guard = set_up();
    own::testPauseReplace::<Async>();
}

#[test]
fn testPauseDuringBody() {
    let _guard = set_up();
    own::testPauseDuringBody::<Async>();
}

#[test]
fn testDnsFailure() {
    let _guard = set_up();
    own::testDnsFailure::<Async>();
}

#[test]
fn testDebugInfoOnDestruct() {
    let _guard = set_up();
    own::testDebugInfoOnDestruct::<Async>();
}

#[test]
fn testFixContentLength() {
    let _guard = set_up();
    own::testFixContentLength::<Async>();
}

#[test]
fn testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet() {
    let _guard = set_up();
    own::testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet::<Async>();
}

#[test]
fn testNegativeTimeout() {
    let _guard = set_up();
    own::testNegativeTimeout::<Async>();
}

#[test]
fn testRedirectAfterPost() {
    let _guard = set_up();
    own::testRedirectAfterPost::<Async>();
}

#[test]
fn testEmptyPut() {
    let _guard = set_up();
    own::testEmptyPut::<Async>();
}

#[test]
fn testNullBody() {
    let _guard = set_up();
    own::testNullBody::<Async>();
}

#[test]
fn testMisspelledScheme() {
    let _guard = set_up();
    own::testMisspelledScheme::<Async>();
}

#[test]
fn testNoPrivateNetwork() {
    let _guard = set_up();
    own::testNoPrivateNetwork::<Async>();
}

#[test]
fn testNoPrivateNetworkWithResolve() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolve::<Async>();
}

#[test]
fn testNoPrivateNetworkWithResolveAndRedirect() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolveAndRedirect::<Async>();
}

#[test]
fn testNoPrivateNetwork304() {
    let _guard = set_up();
    own::testNoPrivateNetwork304::<Async>();
}

#[test]
fn testNoPrivateNetwork302() {
    let _guard = set_up();
    own::testNoPrivateNetwork302::<Async>();
}

#[test]
fn testNoPrivateNetworkStream() {
    let _guard = set_up();
    own::testNoPrivateNetworkStream::<Async>();
}

#[test]
fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode() {
    let _guard = set_up();
    own::testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode::<Async>();
}

#[test]
fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode() {
    let _guard = set_up();
    own::testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode::<Async>();
}

#[test]
fn testNoRedirectWithInvalidLocation() {
    let _guard = set_up();
    own::testNoRedirectWithInvalidLocation::<Async>();
}

#[test]
fn testDefaultContentType() {
    let _guard = set_up();
    own::testDefaultContentType::<Async>();
}

#[test]
fn testHeadRequestWithClosureBody() {
    let _guard = set_up();
    own::testHeadRequestWithClosureBody::<Async>();
}

#[test]
fn testResponseCanBeProcessedAfterClientReset() {
    let _guard = set_up();
    own::testResponseCanBeProcessedAfterClientReset::<Async>();
}

#[test]
fn testQueryPairs() {
    let _guard = set_up();
    own::testQueryPairs::<Async>();
}

#[test]
fn testTrailersAreExposedOnceTheResponseIsComplete() {
    let _guard = set_up();
    own::testTrailersAreExposedOnceTheResponseIsComplete::<Async>();
}

#[test]
fn testTrailersAreEmptyWhenTheServerSentNone() {
    let _guard = set_up();
    own::testTrailersAreEmptyWhenTheServerSentNone::<Async>();
}

#[test]
fn testTrailersAreEmptyWhenNoContentIsExpected() {
    let _guard = set_up();
    own::testTrailersAreEmptyWhenNoContentIsExpected::<Async>();
}

#[test]
fn testTrailersOfAnErrorResponse() {
    let _guard = set_up();
    own::testTrailersOfAnErrorResponse::<Async>();
}

#[test]
fn testTrailersOfARedirectAreNotKept() {
    let _guard = set_up();
    own::testTrailersOfARedirectAreNotKept::<Async>();
}

#[test]
fn testRedirectFromHttpsToHttpIsNotFollowed() {
    let _guard = set_up();
    own::testRedirectFromHttpsToHttpIsNotFollowed::<Async>();
}

#[test]
fn testWithOptionsKeepsTheQueryPairsOfPreviousCalls() {
    let _guard = set_up();
    own::testWithOptionsKeepsTheQueryPairsOfPreviousCalls::<Async>();
}

#[test]
fn testTrailersAreNullBeforeTheResponseCompletes() {
    let _guard = set_up();
    own::testTrailersAreNullBeforeTheResponseCompletes::<Async>();
}

#[test]
fn testTrailersOfAnIncompleteTransferAreNull() {
    let _guard = set_up();
    own::testTrailersOfAnIncompleteTransferAreNull::<Async>();
}

#[test]
fn testTrailersOfAnIncompleteTrailerSectionAreNull() {
    let _guard = set_up();
    for path in [
        "/unterminated-trailers",
        "/truncated-trailers",
        "/oversized-trailers",
    ] {
        own::testTrailersOfAnIncompleteTrailerSectionAreNull::<Async>(path);
    }
}

#[test]
fn testRedirectToADifferentSchemeDropsCredentials() {
    let _guard = set_up();
    own::testRedirectToADifferentSchemeDropsCredentials::<Async>();
}

#[test]
fn testRedirectWithAuth() {
    let _guard = set_up();
    for (_, url, redirect_with_auth) in own::REDIRECT_WITH_AUTH_TESTS {
        own::testRedirectWithAuth::<Async>(url, redirect_with_auth);
    }
}

#[test]
fn testRedirectWithHostHeader() {
    let _guard = set_up();
    for (_, url, redirect_with_auth, expected_host) in own::REDIRECT_WITH_HOST_HEADER_TESTS {
        own::testRedirectWithHostHeader::<Async>(url, redirect_with_auth, expected_host);
    }
}

#[test]
fn testPostToGetRedirect() {
    let _guard = set_up();
    for status in [301, 302, 303] {
        own::testPostToGetRedirect::<Async>(status);
    }
}

#[test]
fn testToStream() {
    let _guard = set_up();
    own::testToStream::<Async>();
}

#[test]
fn testStreamCopyToStream() {
    let _guard = set_up();
    own::testStreamCopyToStream::<Async>();
}

#[test]
fn testToStream404() {
    let _guard = set_up();
    own::testToStream404::<Async>();
}

#[test]
fn testNonBlockingStream() {
    let _guard = set_up();
    own::testNonBlockingStream::<Async>();
}

#[test]
fn testSeekAsyncStream() {
    let _guard = set_up();
    own::testSeekAsyncStream::<Async>();
}

#[test]
fn testResponseStreamRewind() {
    let _guard = set_up();
    own::testResponseStreamRewind::<Async>();
}

#[test]
fn testStreamWrapperStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperStreamRewind::<Async>();
}

#[test]
fn testStreamWrapperWithClientStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperWithClientStreamRewind::<Async>();
}

#[test]
fn testPauseBeforeTheRequestIsSent() {
    let _guard = set_up();
    own::testPauseBeforeTheRequestIsSent::<Async>();
}

#[test]
fn testPauseLongerThanTimeout() {
    let _guard = set_up();
    own::testPauseLongerThanTimeout::<Async>();
}

#[test]
fn testPauseDuringBodyLongerThanTimeout() {
    let _guard = set_up();
    own::testPauseDuringBodyLongerThanTimeout::<Async>();
}

#[test]
fn testPauseCountsTowardMaxDuration() {
    let _guard = set_up();
    own::testPauseCountsTowardMaxDuration::<Async>();
}

#[test]
fn testTransferAfterPauseCountsTowardMaxDuration() {
    let _guard = set_up();
    own::testTransferAfterPauseCountsTowardMaxDuration::<Async>();
}

#[test]
fn testPauseDoesNotDelayTheTimeoutOfOtherResponses() {
    let _guard = set_up();
    own::testPauseDoesNotDelayTheTimeoutOfOtherResponses::<Async>();
}

#[test]
fn testGetContentThrowsWhenCanceledBeforeTheHeaders() {
    let _guard = set_up();
    own::testGetContentThrowsWhenCanceledBeforeTheHeaders::<Async>();
}

#[test]
fn testGetContentThrowsWhenCanceledDuringTheBody() {
    let _guard = set_up();
    own::testGetContentThrowsWhenCanceledDuringTheBody::<Async>();
}

#[test]
fn testCancelingAResponseWhileStreamingKeepsStreamingTheOthers() {
    let _guard = set_up();
    own::testCancelingAResponseWhileStreamingKeepsStreamingTheOthers::<Async>();
}

#[test]
fn testPipeBody() {
    let _guard = set_up();
    own::testPipeBody::<Async>();
}

#[test]
fn testNoPrivateNetworkWithUserinfoAndRedirect() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithUserinfoAndRedirect::<Async>();
}

#[test]
fn testUserinfoFollowsRedirectsToTheSameOriginOnly() {
    let _guard = set_up();
    own::testUserinfoFollowsRedirectsToTheSameOriginOnly::<Async>();
}

#[test]
fn testProxyDoesNotReceiveTheFragment() {
    let _guard = set_up();
    own::testProxyDoesNotReceiveTheFragment::<Async>();
}

#[test]
fn testRedirectToTheFirstLocation() {
    let _guard = set_up();
    own::testRedirectToTheFirstLocation::<Async>();
}

#[test]
fn testWithOptionsKeepsTheQueryOfPreviousCalls() {
    let _guard = set_up();
    own::testWithOptionsKeepsTheQueryOfPreviousCalls::<Async>();
}

#[test]
fn testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests() {
    let _guard = set_up();
    own::testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests::<Async>();
}

#[test]
fn testUserinfoIsNotReported() {
    let _guard = set_up();
    let client = Async::get_http_client("testUserinfoIsNotReported");
    own::testUserinfoIsNotReported::<Async>(&client, &TestLogger::default());
}

#[test]
fn testConnectionClosedBeforeTheEndOfTheHeadersIsATransportError() {
    let _guard = set_up();
    native::connection_closed_before_the_end_of_the_headers::<Async>();
    native::connection_closed_after_early_hints::<Async>();
}

#[test]
fn testConnectionClosedAfterTheEndOfTheHeadersIsNotAnError() {
    let _guard = set_up();
    native::connection_closed_after_the_end_of_the_headers::<Async>(
        &native::CLOSED_AFTER_THE_HEADERS,
    );
}

#[test]
fn testIdleTimeoutBeforeTheEndOfTheHeadersIsATransportError() {
    let _guard = set_up();
    native::idle_timeout_before_the_end_of_the_headers::<Async>();
}

#[test]
fn testProxyAuthorizationIsNotSentThroughTheTunnel() {
    let _guard = set_up();
    native::proxy_authorization_is_not_sent_through_the_tunnel::<Async>();
}

fn cancel_from_on_progress_ends_the_stream(client: &impl HttpClientInterface) {
    let (response, cancel) = own::CancelFromOnProgress::request(client);
    cancel.arm();

    for item in client.stream(vec![Arc::clone(&response)], None) {
        item.unwrap();
    }

    assert_eq!(
        Value::from("Response has been canceled."),
        response.get_info(Some("error"))
    );
}

#[test]
fn testCancelFromOnProgressEndsTheStream() {
    let _guard = set_up();
    let curl = CurlHttpClient::default_client;
    cancel_from_on_progress_ends_the_stream(&AsyncDecorator::new(curl(), Some(yield_chunk())));
    cancel_from_on_progress_ends_the_stream(&RetryableHttpClient::new(curl(), None, 0, None));
}

#[test]
fn testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects() {
    let _guard = set_up();
    own::testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects::<Async>();
}

#[test]
fn testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects() {
    let _guard = set_up();
    own::testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects::<Async>();
}

#[test]
fn testNoPrivateNetworkBlocksRedirectsBeforeConnecting() {
    let _guard = set_up();
    own::testNoPrivateNetworkBlocksRedirectsBeforeConnecting::<Async>();
}

#[test]
fn testNoPrivateNetworkChecksHostNamesBehindAProxy() {
    let _guard = set_up();
    own::testNoPrivateNetworkChecksHostNamesBehindAProxy::<Async>();
}

#[test]
fn testBodyIsKeptWhenRedirectingNonPostRequests() {
    let _guard = set_up();
    own::testBodyIsKeptWhenRedirectingNonPostRequests::<Async>();
}

#[test]
fn testPreConnect() {
    let _guard = set_up();
    own::testPreConnect::<Async>();
}

#[test]
fn testPreConnectPreventsTheConnection() {
    let _guard = set_up();
    own::testPreConnectPreventsTheConnection::<Async>();
}

#[test]
fn testPreConnectWithProxy() {
    let _guard = set_up();
    own::testPreConnectWithProxy::<Async>();
}

#[test]
fn testPreConnectMaxRedirects() {
    let _guard = set_up();
    own::testPreConnectMaxRedirects::<Async>();
}

#[test]
fn testPreConnectIsNotCalledForRedirectsThatAreNotFollowed() {
    let _guard = set_up();
    own::testPreConnectIsNotCalledForRedirectsThatAreNotFollowed::<Async>();
}

#[test]
fn testStalledStreamAbortsUpload() {
    let _guard = set_up();
    native::aborted_upload::<Async>(native::stalled_stream());
}

#[test]
fn testFailedBodyReadAbortsUpload() {
    let _guard = set_up();
    native::aborted_upload::<Async>(native::unreadable_stream());
}

#[test]
fn testSeveralInformationalResponses() {
    let _guard = set_up();
    native::several_informational_responses::<Async>();
}

#[rstest]
#[case(native::CHUNKED_BODIES[0])]
#[case(native::CHUNKED_BODIES[1])]
fn testChunkedBody(#[case] reply: &'static str) {
    let _guard = set_up();
    native::chunked_body::<Async>(reply);
}

#[rstest]
#[case(native::NO_BODY[0])]
#[case(native::NO_BODY[1])]
#[case(native::NO_BODY[2])]
fn testOnProgressIsCalledOnCompletionWhenNoBodyIsExpected(
    #[case] reply: (&str, &'static str, i64),
) {
    let _guard = set_up();
    native::on_progress_without_a_body::<Async>(reply);
}

#[test]
fn testNoticeWhileSendingTheRequestIsATransportError() {
    let _guard = set_up();
    native::notice_while_sending_the_request();
}

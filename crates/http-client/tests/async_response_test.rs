//! Port of Symfony\Component\HttpClient\Tests\Response\AsyncResponseTest.php:
//! the guard against wrapped responses that were consumed out of band,
//! with `MockHttpClient`.
//!
//! Upstream: symfony/http-client Tests/Response/AsyncResponseTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_client::chunk::ErrorChunk;
use php2rs_rustfony_http_client::contracts::ResponseInterface;
use php2rs_rustfony_http_client::internal::generator::Generator;
use php2rs_rustfony_http_client::response::{AsyncResponse, ChunkIter, Passthru};
use php2rs_rustfony_http_client::{
    Chunk, Exception, HttpClientInterface, MockHttpClient, MockResponse, Response, ResponseFactory,
    ResponseStream, async_decorator_trait,
};

use crate::http_client_test_case::expect_exception;
use crate::php::{assoc, s};

fn mock(responses: Vec<Arc<MockResponse>>) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::sequence(
        responses.into_iter().map(Into::into),
    ))
}

fn passthru(
    f: impl Fn(
        Chunk,
        php2rs_rustfony_http_client::response::AsyncContext,
    ) -> Result<Option<ChunkIter>, Exception>
    + Send
    + Sync
    + 'static,
) -> Passthru {
    Arc::new(f)
}

fn assert_consumed(result: Result<php2rs_compatibility_tools::value::PhpString, Exception>) {
    let e = expect_exception(result, "LogicException");
    assert!(
        String::from_utf8_lossy(e.message().as_bytes())
            .contains("is already consumed and cannot be managed by"),
        "{:?}",
        e.message()
    );
}

#[test]
fn testReplacingTheResponseByAConsumedOneRearmsTheConsumptionGuard() {
    let client2 = Arc::new(mock(vec![MockResponse::new(
        "second body",
        PhpArray::new(),
    )]));

    let passthru = passthru(move |chunk, context| {
        let client2 = Arc::clone(&client2);
        Ok(Some(Box::new(Generator::new(move |co| async move {
            if chunk.get_error().is_some() || !chunk.is_first()? {
                co.yield_(chunk).await;

                return Ok(());
            }

            let response = client2.request("GET", b"http://example.com/second", PhpArray::new())?;
            response.get_status_code()?;
            context.replace_response(response);
            Ok(())
        }))))
    });

    let response = AsyncResponse::new(
        Arc::new(mock(vec![MockResponse::new("first body", PhpArray::new())])),
        "GET",
        b"http://example.com/",
        PhpArray::new(),
        Some(passthru),
    )
    .unwrap();

    assert_consumed(response.get_content(true));
}

/// The anonymous `DecoratorTrait` class: its `request()` reads the status.
struct Consuming(MockHttpClient);

impl HttpClientInterface for Consuming {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        let response = self.0.request(method, url, options)?;
        response.get_status_code()?;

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
fn testStreamingAConsumedResponseWithoutPassthruHitsTheConsumptionGuard() {
    let decorated = Consuming(mock(vec![MockResponse::new("body", PhpArray::new())]));

    let response = AsyncResponse::new(
        Arc::new(decorated),
        "GET",
        b"http://example.com/",
        PhpArray::new(),
        None,
    )
    .unwrap();

    assert_consumed(response.get_content(true));
}

#[test]
fn testGettingTheContentTwiceIsNotMistakenForOutOfBandConsumption() {
    let passthru = passthru(|chunk, _context| {
        Ok(Some(Box::new(Generator::new(move |co| async move {
            co.yield_(chunk).await;
            Ok(())
        }))))
    });

    let response = AsyncResponse::new(
        Arc::new(mock(vec![MockResponse::new("body", PhpArray::new())])),
        "GET",
        b"http://example.com/",
        PhpArray::new(),
        Some(passthru),
    )
    .unwrap();

    assert_eq!(b"body", response.get_content(true).unwrap().as_bytes());
    assert_eq!(b"body", response.get_content(true).unwrap().as_bytes());
}

/// The anonymous `AsyncDecoratorTrait` class of
/// `testAbandonedReplacementResponseDoesNotThrowOnDestruct()`.
struct Redirecting(Arc<MockHttpClient>);

impl HttpClientInterface for Redirecting {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        let passthru = passthru(|chunk, context| {
            Ok(Some(Box::new(Generator::new(move |co| async move {
                if chunk.get_error().is_some() || !chunk.is_first()? {
                    co.yield_(chunk).await;

                    return Ok(());
                }

                let url = context
                    .get_info(Some("redirect_url"))
                    .to_php_string()
                    .unwrap_or_default();
                context.replace_request("GET", url.as_bytes(), PhpArray::new())?;

                co.yield_(
                    Arc::new(ErrorChunk::timeout(chunk.get_offset(), "Simulated timeout")) as Chunk,
                )
                .await;
                Ok(())
            }))))
        });
        Ok(AsyncResponse::new(
            Arc::clone(&self.0) as Arc<dyn HttpClientInterface>,
            method,
            url,
            options,
            Some(passthru),
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, "HttpClientInterface@anonymous")
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self, Exception> {
        Ok(Self(Arc::clone(&self.0)))
    }
}

/// When an error chunk has been yielded and the response is then dropped while a replacement
/// request is in flight, the replacement is abandoned before anything could check its status:
/// destructing it must not throw, the app already got the error.
#[test]
fn testAbandonedReplacementResponseDoesNotThrowOnDestruct() {
    let client = Redirecting(Arc::new(mock(vec![
        MockResponse::new(
            "",
            assoc([
                ("http_code", Value::Int(302)),
                ("redirect_url", s("http://example.com/redirected")),
            ]),
        ),
        MockResponse::new("", assoc([("http_code", Value::Int(301))])),
    ])));

    let response = client
        .request("GET", b"http://example.com/", PhpArray::new())
        .unwrap();

    for item in client.stream(vec![Arc::clone(&response)], None) {
        let (_, chunk) = item.unwrap();
        if chunk.is_timeout().unwrap() {
            break;
        }
    }

    let response: Arc<AsyncResponse> = response
        .into_any()
        .downcast()
        .unwrap_or_else(|_| panic!("an AsyncResponse"));
    response.do_destruct().unwrap();
}

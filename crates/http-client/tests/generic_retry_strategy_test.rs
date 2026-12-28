//! Port of Symfony\Component\HttpClient\Tests\Retry\GenericRetryStrategyTest.php.
//!
//! Upstream: symfony/http-client Tests/Retry/GenericRetryStrategyTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_client::response::AsyncContext;
use php2rs_rustfony_http_client::retry::{GenericRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_http_client::{
    Exception, HttpClientInterface, MockHttpClient, MockResponse, ResponseFactory,
};

use crate::php::{assoc, s};

fn get_context(retry_count: i64, method: &str, url: &str, status_code: i64) -> AsyncContext {
    let info = assoc([
        ("retry_count", Value::Int(retry_count)),
        ("http_method", s(method)),
        ("url", s(url)),
        ("http_code", Value::Int(status_code)),
    ]);
    let response = MockResponse::new("", info.clone());

    AsyncContext::standalone(
        None,
        Arc::new(MockHttpClient::with_factory(ResponseFactory::None))
            as Arc<dyn HttpClientInterface>,
        response,
        info,
        None,
        0,
    )
}

fn transport_exception() -> Exception {
    Exception::transport("")
}

#[test]
fn testShouldRetry() {
    // provideRetryable()
    for (method, code, exception) in [
        ("GET", 200, Some(transport_exception())),
        ("GET", 500, None),
        ("POST", 429, None),
    ] {
        let strategy = GenericRetryStrategy::default();

        assert_eq!(
            Some(true),
            strategy
                .should_retry(
                    &get_context(0, method, "http://example.com/", code),
                    None,
                    exception.as_ref()
                )
                .unwrap(),
            "{method} {code}"
        );
    }
}

#[test]
fn testShouldNotRetry() {
    // provideNotRetryable()
    for (method, code, exception) in [
        ("POST", 200, None),
        ("POST", 200, Some(transport_exception())),
        ("POST", 500, None),
    ] {
        let strategy = GenericRetryStrategy::default();

        assert_eq!(
            Some(false),
            strategy
                .should_retry(
                    &get_context(0, method, "http://example.com/", code),
                    None,
                    exception.as_ref()
                )
                .unwrap(),
            "{method} {code}"
        );
    }
}

#[test]
fn testGetDelay() {
    // provideDelay(): delay, multiplier, maxDelay, previousRetries, expectedDelay
    let cases: [(i64, i64, i64, i64, i64); 15] = [
        (1000, 1, 5000, 0, 1000),
        (1000, 1, 5000, 1, 1000),
        (1000, 1, 5000, 2, 1000),
        (1000, 2, 10000, 0, 1000),
        (1000, 2, 10000, 1, 2000),
        (1000, 2, 10000, 2, 4000),
        (1000, 2, 10000, 3, 8000),
        (1000, 2, 10000, 4, 10000), // max hit
        (1000, 2, 0, 4, 16000),     // no max
        (1000, 3, 10000, 0, 1000),
        (1000, 3, 10000, 1, 3000),
        (1000, 3, 10000, 2, 9000),
        (1000, 1, 500, 0, 500), // max hit immediately
        // never a delay
        (0, 2, 10000, 0, 0),
        (0, 2, 10000, 1, 0),
    ];
    for (delay, multiplier, max_delay, previous_retries, expected_delay) in cases {
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP's int argument to a float parameter"
        )]
        let strategy =
            GenericRetryStrategy::new(PhpArray::new(), delay, multiplier as f64, max_delay, 0.0)
                .unwrap();

        assert_eq!(
            expected_delay,
            strategy
                .get_delay(
                    &get_context(previous_retries, "GET", "http://example.com/", 200),
                    None,
                    None
                )
                .unwrap(),
            "{delay} {multiplier} {max_delay} {previous_retries}"
        );
    }
}

#[test]
fn testJitter() {
    // provideJitter(): multiplier, previousRetries
    for (multiplier, previous_retries) in [(1.0, 0), (1.1, 2)] {
        let strategy =
            GenericRetryStrategy::new(PhpArray::new(), 1000, multiplier, 0, 1.0).unwrap();
        let mut min = 2000;
        let mut max = 0;
        for _ in 0..50 {
            let delay = strategy
                .get_delay(
                    &get_context(previous_retries, "GET", "http://example.com/", 200),
                    None,
                    None,
                )
                .unwrap();
            min = min.min(delay);
            max = max.max(delay);
        }
        assert!(1000 <= max - min, "{multiplier}: {min}..{max}");
        assert!(1000 <= max, "{multiplier}: {max}");
        assert!(min <= 1000, "{multiplier}: {min}");
    }
}

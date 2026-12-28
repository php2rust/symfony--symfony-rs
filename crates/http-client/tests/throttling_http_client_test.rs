//! Upstream: symfony/http-client Tests/ThrottlingHttpClientTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use php2rs_rustfony_http_client::callback::Callback;
use php2rs_rustfony_http_client::throttling_http_client::ThrottlingHttpClient;
use php2rs_rustfony_http_client::{
    HttpClientInterface, MockHttpClient, MockResponse, ResponseFactory,
};
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::{RateLimiterFactory, RateLimiterFactoryInterface, php};

use crate::php::{assoc, s};
use crate::shutdown_clients::client_forwards_the_shutdown_flag;

/// `assertEqualsWithDelta($expected, $actual, $delta)`.
#[track_caller]
fn assert_delta(expected: f64, actual: f64, delta: f64) {
    assert!(
        (expected - actual).abs() <= delta,
        "{actual} is not within {delta} of {expected}"
    );
}

/// The duration a pause handler was called with.
fn duration(arguments: &[Value]) -> f64 {
    match arguments.first() {
        Some(Value::Float(duration)) => *duration,
        other => panic!("not a float duration: {other:?}"),
    }
}

/// `new MockResponse('', ['http_code' => 200, 'pause_handler' => $handler])`.
fn response(pause_handler: Value) -> Arc<MockResponse> {
    MockResponse::new(
        "",
        assoc([
            ("http_code", Value::Int(200)),
            ("pause_handler", pause_handler),
        ]),
    )
}

#[test]
fn testThrottling() {
    let fail_pause_handler = || {
        Callback::object(|arguments| {
            panic!(
                "The pause handler should't have been called, but it was called with {:.6}.",
                duration(arguments)
            )
        })
    };

    let pause_handler = |expected_duration: f64| {
        Callback::object(move |arguments| {
            assert_delta(expected_duration, duration(arguments), 1.0);
            Ok(Value::Null)
        })
    };

    let rate_limiter_factory = RateLimiterFactory::new(
        &assoc([
            ("id", s("token_bucket")),
            ("policy", s("token_bucket")),
            ("limit", Value::Int(2)),
            (
                "rate",
                Value::Array(assoc([
                    ("interval", s("5 seconds")),
                    ("amount", Value::Int(2)),
                ])),
            ),
        ]),
        Arc::new(InMemoryStorage::new()),
    )
    .unwrap();

    let client = ThrottlingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence(
            [
                response(fail_pause_handler()),
                response(fail_pause_handler()),
                response(pause_handler(5.0)),
                response(pause_handler(5.0)),
                response(pause_handler(10.0)),
            ]
            .into_iter()
            .map(Into::into),
        )),
        rate_limiter_factory.create(None).unwrap(),
    );

    client
        .request("GET", b"http://example.com/foo", PhpArray::new())
        .unwrap();
    client
        .request("GET", b"http://example.com/bar", PhpArray::new())
        .unwrap();
    client
        .request("GET", b"http://example.com/baz", PhpArray::new())
        .unwrap();
    client
        .request("GET", b"http://example.com/qux", PhpArray::new())
        .unwrap();
    client
        .request("GET", b"http://example.com/corge", PhpArray::new())
        .unwrap();
}

/// `#[Group('time-sensitive')]`: the clock is mocked, so `usleep()`
/// moves it.
#[test]
fn testThrottlingWithoutPauseHandler() {
    let _clock = clock::mock_at(clock::microtime());
    let rate_limiter_factory = RateLimiterFactory::new(
        &assoc([
            ("id", s("token_bucket")),
            ("policy", s("token_bucket")),
            ("limit", Value::Int(1)),
            ("rate", Value::Array(assoc([("interval", s("5 seconds"))]))),
        ]),
        Arc::new(InMemoryStorage::new()),
    )
    .unwrap();

    let client = ThrottlingHttpClient::new(
        MockHttpClient::new(ResponseFactory::None, None),
        rate_limiter_factory.create(None).unwrap(),
    );

    let start = php::microtime();
    client
        .request("GET", b"http://example.com/foo", PhpArray::new())
        .unwrap();
    client
        .request("GET", b"http://example.com/bar", PhpArray::new())
        .unwrap();

    assert_delta(5.0, php::microtime() - start, 1.0);
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    client_forwards_the_shutdown_flag(|inner| {
        let factory = RateLimiterFactory::new(
            &assoc([("id", s("foo")), ("policy", s("no_limit"))]),
            Arc::new(InMemoryStorage::new()),
        )
        .unwrap();
        ThrottlingHttpClient::new(inner, factory.create(None).unwrap())
    });
}

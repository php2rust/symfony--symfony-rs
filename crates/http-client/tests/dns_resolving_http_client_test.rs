//! Port of Symfony\Component\HttpClient\Tests\DnsResolvingHttpClientTest.php.
//!
//! A resolver is a closure or a [`DnsResolver`]; the `ResetInterface`
//! resolver of `testResetIsForwardedToResolver()` implements its `reset()`.
//!
//! Upstream: symfony/http-client Tests/DnsResolvingHttpClientTest.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_http_client::{
    DnsResolver, DnsResolvingHttpClient, FactoryItem, HttpClientInterface, MockHttpClient,
    MockResponse, ResponseFactory, Returned,
};

use crate::http_client_test_case::{options, request, text};
use crate::php::{assoc, s, strings};

/// `$options['resolve'][$host] ?? null`.
fn resolved(options: &PhpArray, host: &str) -> Option<String> {
    match options.get(&Key::from("resolve")) {
        Some(Value::Array(resolve)) => resolve.get(&Key::from(host)).map(text),
        _ => None,
    }
}

fn ok() -> Returned {
    Returned::from(MockResponse::new("OK", PhpArray::new()))
}

#[test]
fn testResolverIsCalledOnRequest() {
    let resolved_hosts = Arc::new(Mutex::new(Vec::<String>::new()));
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(Some("1.2.3.4".to_owned()), resolved(options, "example.com"));

        Ok(ok())
    }));

    let hosts = Arc::clone(&resolved_hosts);
    let client = DnsResolvingHttpClient::new(mock_client, move |host: &[u8]| {
        hosts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(String::from_utf8_lossy(host).into_owned());

        Some(b"1.2.3.4".to_vec())
    });
    let response = request(&client, "GET", "http://example.com/", PhpArray::new());

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!("OK", response.get_content(true).unwrap().to_string());
    assert_eq!(vec!["example.com"], *resolved_hosts.lock().unwrap());
}

#[test]
fn testResolverReturningNullFallsBackToTransport() {
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(None, resolved(options, "example.com"));

        Ok(ok())
    }));

    let client = DnsResolvingHttpClient::new(mock_client, |_: &[u8]| None);

    assert_eq!(
        200,
        request(&client, "GET", "http://example.com/", PhpArray::new())
            .get_status_code()
            .unwrap()
    );
}

#[test]
fn testResolverIsCalledOnRedirect() {
    let resolved_hosts = Arc::new(Mutex::new(Vec::<String>::new()));
    let responses = vec![
        FactoryItem::from(MockResponse::new(
            "",
            assoc([
                ("http_code", Value::Int(302)),
                ("redirect_url", s("http://other.example.com/target")),
            ]),
        )),
        FactoryItem::Callback(Arc::new(|_: &str, url: &[u8], options: &PhpArray| {
            assert_eq!(b"http://other.example.com/target", url);
            assert_eq!(
                Some("10.0.0.2".to_owned()),
                resolved(options, "other.example.com")
            );

            Ok(Returned::from(MockResponse::new(
                "Redirected",
                PhpArray::new(),
            )))
        })),
    ];

    let hosts = Arc::clone(&resolved_hosts);
    let client = DnsResolvingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence(responses)),
        move |host: &[u8]| {
            let mut hosts = hosts.lock().unwrap_or_else(PoisonError::into_inner);
            hosts.push(String::from_utf8_lossy(host).into_owned());

            Some(format!("10.0.0.{}", hosts.len()).into_bytes())
        },
    );
    let response = request(&client, "GET", "http://example.com/", PhpArray::new());

    assert_eq!(
        "Redirected",
        response.get_content(true).unwrap().to_string()
    );
    assert_eq!(
        vec!["example.com", "other.example.com"],
        *resolved_hosts.lock().unwrap()
    );
}

#[test]
fn testPostBecomesGetOnRedirect() {
    let responses = vec![
        FactoryItem::from(MockResponse::new(
            "",
            assoc([
                ("http_code", Value::Int(302)),
                ("redirect_url", s("http://example.com/target")),
            ]),
        )),
        FactoryItem::Callback(Arc::new(|method: &str, _: &[u8], _: &PhpArray| {
            assert_eq!("GET", method);

            Ok(Returned::from(MockResponse::new(
                "Redirected",
                PhpArray::new(),
            )))
        })),
    ];

    let client = DnsResolvingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence(responses)),
        |_: &[u8]| Some(b"1.2.3.4".to_vec()),
    );

    assert_eq!(
        "Redirected",
        request(
            &client,
            "POST",
            "http://example.com/",
            options([("body", s("foo"))])
        )
        .get_content(true)
        .unwrap()
        .to_string()
    );
}

#[test]
fn testIpHostsAreNotResolved() {
    for url in [
        "http://93.184.216.34/",
        "http://[2606:2800:220:1:248:1893:25c8:1946]/",
    ] {
        let resolver_called = Arc::new(AtomicBool::new(false));
        let called = Arc::clone(&resolver_called);
        let client = DnsResolvingHttpClient::new(
            MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
                "OK",
                PhpArray::new(),
            ))),
            move |_: &[u8]| {
                called.store(true, Ordering::SeqCst);

                None
            },
        );

        assert_eq!(
            200,
            request(&client, "GET", url, PhpArray::new())
                .get_status_code()
                .unwrap(),
            "{url}"
        );
        assert!(!resolver_called.load(Ordering::SeqCst), "{url}");
    }
}

#[test]
fn testExplicitResolveOptionIsNotOverridden() {
    let resolver_called = Arc::new(AtomicBool::new(false));
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(Some("5.5.5.5".to_owned()), resolved(options, "example.com"));

        Ok(ok())
    }));

    let called = Arc::clone(&resolver_called);
    let client = DnsResolvingHttpClient::new(mock_client, move |_: &[u8]| {
        called.store(true, Ordering::SeqCst);

        Some(b"9.9.9.9".to_vec())
    });
    let response = request(
        &client,
        "GET",
        "http://example.com/",
        options([(
            "resolve",
            Value::Array(assoc([("example.com", s("5.5.5.5"))])),
        )]),
    );
    drop(response);

    assert!(!resolver_called.load(Ordering::SeqCst));
}

#[test]
fn testWithOptions() {
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(Some("1.2.3.4".to_owned()), resolved(options, "example.com"));
        let headers = options.get(&Key::from("headers")).expect("headers");
        assert!(strings(headers).contains(&"x-foo: bar".to_owned()));

        Ok(ok())
    }));

    let client = DnsResolvingHttpClient::new(mock_client, |_: &[u8]| Some(b"1.2.3.4".to_vec()))
        .with_options(options([(
            "headers",
            Value::Array(assoc([("x-foo", s("bar"))])),
        )]))
        .unwrap();

    assert_eq!(
        200,
        request(&client, "GET", "http://example.com/", PhpArray::new())
            .get_status_code()
            .unwrap()
    );
}

/// The anonymous `ResetInterface` resolver of
/// `testResetIsForwardedToResolver()`.
#[derive(Default)]
struct ResettableResolver {
    reset_count: Arc<AtomicUsize>,
}

impl DnsResolver for ResettableResolver {
    fn resolve(&self, _host: &[u8]) -> Option<Vec<u8>> {
        None
    }

    fn reset(&self) {
        self.reset_count.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn testResetIsForwardedToResolver() {
    let resolver = ResettableResolver::default();
    let reset_count = Arc::clone(&resolver.reset_count);

    let client = DnsResolvingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        resolver,
    );
    client.reset();

    assert_eq!(1, reset_count.load(Ordering::SeqCst));
}

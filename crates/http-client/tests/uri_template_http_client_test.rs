//! Port of Symfony\Component\HttpClient\Tests\UriTemplateHttpClientTest.php.
//!
//! Upstream: symfony/http-client Tests/UriTemplateHttpClientTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_http_client::uri_template_http_client::Expander;
use php2rs_rustfony_http_client::{
    HttpClientInterface, MockHttpClient, MockResponse, ResponseFactory, Returned,
    UriTemplateHttpClient,
};

use crate::http_client_test_case::expect_exception;
use crate::php::{assoc, s};
use crate::shutdown_clients::client_forwards_the_shutdown_flag;

const INVALID_ARGUMENT: &str = "InvalidArgumentException";

fn mock_client() -> MockHttpClient {
    MockHttpClient::new(ResponseFactory::None, None)
}

fn expander(f: impl Fn(&[u8], &PhpArray) -> Vec<u8> + Send + Sync + 'static) -> Expander {
    Arc::new(move |url: &[u8], vars: &PhpArray| Ok(f(url, vars)))
}

/// `$this->fail(...)`.
fn fail() -> Expander {
    expander(|_, _| panic!("the expander is not called"))
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testExpanderIsCalled() {
    let client = UriTemplateHttpClient::new(
        mock_client(),
        Some(expander(|url, vars| {
            assert_eq!(b"https://foo.tld/{version}/{resource}{?page}", url);
            assert_eq!(
                &assoc([
                    ("version", s("v2")),
                    ("resource", s("users")),
                    ("page", Value::Int(33)),
                ]),
                vars
            );

            b"https://foo.tld/v2/users?page=33".to_vec()
        })),
        assoc([("version", s("v2"))]),
    );
    assert_eq!(
        s("https://foo.tld/v2/users?page=33"),
        client
            .request(
                "GET",
                b"https://foo.tld/{version}/{resource}{?page}",
                assoc([(
                    "vars",
                    Value::Array(assoc([("resource", s("users")), ("page", Value::Int(33))])),
                )]),
            )
            .unwrap()
            .get_info(Some("url"))
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testWithOptionsAppendsVarsToDefaultVars() {
    let client = UriTemplateHttpClient::new(
        mock_client(),
        Some(expander(|url, vars| {
            assert_eq!(b"https://foo.tld/{bar}", url);
            assert_eq!(&assoc([("bar", s("ccc"))]), vars);

            b"https://foo.tld/ccc".to_vec()
        })),
        PhpArray::new(),
    );
    assert_eq!(
        s("https://foo.tld/{bar}"),
        client
            .request("GET", b"https://foo.tld/{bar}", PhpArray::new())
            .unwrap()
            .get_info(Some("url"))
    );

    let client = client
        .with_options(assoc([("vars", Value::Array(assoc([("bar", s("ccc"))])))]))
        .unwrap();
    assert_eq!(
        s("https://foo.tld/ccc"),
        client
            .request("GET", b"https://foo.tld/{bar}", PhpArray::new())
            .unwrap()
            .get_info(Some("url"))
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testExpanderIsNotCalledWithEmptyVars() {
    let client = UriTemplateHttpClient::new(mock_client(), Some(fail()), PhpArray::new());
    client
        .request(
            "GET",
            b"https://foo.tld/bar",
            assoc([("vars", Value::Array(PhpArray::new()))]),
        )
        .unwrap();
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testExpanderIsNotCalledWithNoVarsAtAll() {
    let client = UriTemplateHttpClient::new(mock_client(), Some(fail()), PhpArray::new());
    client
        .request("GET", b"https://foo.tld/bar", PhpArray::new())
        .unwrap();
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testRequestWithNonArrayVarsOption() {
    let e = expect_exception(
        UriTemplateHttpClient::new(mock_client(), None, PhpArray::new()).request(
            "GET",
            b"https://foo.tld",
            assoc([("vars", s("should be an array"))]),
        ),
        INVALID_ARGUMENT,
    );
    assert_eq!(
        b"The \"vars\" option must be an array.".as_slice(),
        e.message().as_bytes()
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testWithOptionsWithNonArrayVarsOption() {
    // new \stdClass(): any value that is not an array
    let e = expect_exception(
        UriTemplateHttpClient::new(mock_client(), None, PhpArray::new())
            .with_options(assoc([("vars", Value::Bool(true))]))
            .map(|_| ()),
        INVALID_ARGUMENT,
    );
    assert_eq!(
        b"The \"vars\" option must be an array.".as_slice(),
        e.message().as_bytes()
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testVarsOptionIsNotPropagated() {
    let client = UriTemplateHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
            assert!(options.get(&Key::from("vars")).is_none());

            Ok(Returned::from(MockResponse::new("", PhpArray::new())))
        })),
        Some(expander(|_, _| b"ccc".to_vec())),
        PhpArray::new(),
    );

    client
        .with_options(assoc([("vars", Value::Array(assoc([("foo", s("bar"))])))]))
        .unwrap()
        .request(
            "GET",
            b"https://foo.tld",
            assoc([("vars", Value::Array(assoc([("foo2", s("bar2"))])))]),
        )
        .unwrap();
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    client_forwards_the_shutdown_flag(|inner| {
        UriTemplateHttpClient::new(inner, None, PhpArray::new())
    });
}

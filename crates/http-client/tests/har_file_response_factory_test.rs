//! Port of Symfony\Component\HttpClient\Tests\Test\HarFileResponseFactoryTest.php.
//!
//! The archives are upstream's fixtures, in tests/Fixtures/har.
//!
//! Upstream: symfony/http-client Tests/Test/HarFileResponseFactoryTest.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_http_client::test::HarFileResponseFactory;
use symfony_http_client::{HttpClientInterface, MockHttpClient};

use crate::http_client_test_case::expect_exception;
use crate::php::{assoc, s};

/// `$this->fixtureDir`.
fn fixture_dir() -> String {
    format!("{}/tests/Fixtures/har", env!("CARGO_MANIFEST_DIR"))
}

fn client(archive: &str, base_uri: &str) -> MockHttpClient {
    let factory = Arc::new(HarFileResponseFactory::new(format!(
        "{}/{archive}",
        fixture_dir()
    )));
    MockHttpClient::new(factory.into(), Some(base_uri))
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testResponseGeneration() {
    let client = client("symfony.com_archive.har", "https://symfony.com");

    let response = client
        .request("GET", b"/releases.json", PhpArray::new())
        .unwrap();

    assert_eq!(200, response.get_status_code().unwrap());

    let body = response.to_array(true).unwrap();
    let headers = response.get_headers(true).unwrap();

    assert_eq!(23, headers.len());
    assert!(body.get(&Key::from("symfony_versions")).is_some());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testResponseGenerationWithPayload() {
    let client = client(
        "graphql.github.io_archive.har",
        "https://swapi-graphql.netlify.app",
    );
    let query = "{\n  allFilms(first: 5) {\n    edges {\n      node {\n        title\n        director\n      }\n    }\n    totalCount\n  }\n}";

    let response = client
        .request(
            "POST",
            b"/graphql",
            assoc([("json", Value::Array(assoc([("query", s(query))])))]),
        )
        .unwrap();

    assert_eq!(200, response.get_status_code().unwrap());

    let body = response.to_array(true).unwrap();
    // In fixture file first response is "allPlanets"
    let Some(Value::Array(data)) = body.get(&Key::from("data")) else {
        panic!("data is an array");
    };
    assert!(data.get(&Key::from("allFilms")).is_some());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testFactoryThrowsWhenUnableToMatchResponse() {
    let client = client("symfony.com_archive.har", "https://symfony.com");

    expect_exception(
        client.request("GET", b"/not-found", PhpArray::new()),
        "Symfony\\Component\\HttpClient\\Exception\\TransportException",
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testFactoryThrowsWhenJsonIsInvalid() {
    let client = client("invalid_archive.har", "https://symfony.com");

    expect_exception(
        client.request("GET", b"/releases.json", PhpArray::new()),
        "JsonException",
    );
}

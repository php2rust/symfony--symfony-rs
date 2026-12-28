//! Port of Symfony\Component\HttpClient\Tests\Test\HarFileResponseFactoryTest.php.
//!
//! The archives are upstream's fixtures, in tests/Fixtures/har.
//!
//! Upstream: symfony/http-client Tests/Test/HarFileResponseFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_client::retry::GenericRetryStrategy;
use php2rs_rustfony_http_client::test::HarFileResponseFactory;
use php2rs_rustfony_http_client::{HttpClientInterface, MockHttpClient, RetryableHttpClient};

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
fn testRetryWithMaxDuration() {
    let client = RetryableHttpClient::new(
        client("symfony.com_archive.har", "https://symfony.com"),
        Some(Arc::new(
            GenericRetryStrategy::new(php_array![200], 0, 2.0, 0, 0.1).unwrap(),
        )),
        1,
        None,
    );

    let response = client
        .request("GET", b"/releases.json", php_array!["max_duration" => 10])
        .unwrap();

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(Value::Int(1), response.get_info(Some("retry_count")));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testFactoryThrowsWhenUnableToMatchResponse() {
    let client = client("symfony.com_archive.har", "https://symfony.com");

    let e = expect_exception(
        client.request("GET", b"/not-found", PhpArray::new()),
        "Symfony\\Component\\HttpClient\\Exception\\TransportException",
    );
    assert_eq!(
        format!(
            "File \"{}/symfony.com_archive.har\" does not contain a response for HTTP request \"GET\" \"https://symfony.com/not-found\".",
            fixture_dir()
        ),
        e.message().to_string()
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

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testRepeatedEntriesAreReplayedInOrder() {
    let entry = |status: i64| {
        format!(
            r#"{{"startedDateTime": "2026-01-01T00:00:00.000Z", "request": {{"method": "GET", "url": "https://symfony.com/poll"}}, "response": {{"status": {status}, "headers": [], "content": {{"text": ""}}}}}}"#
        )
    };
    let file = std::env::temp_dir().join(format!("har{}", std::process::id()));
    let har = format!(
        r#"{{"log": {{"entries": [{}, {}]}}}}"#,
        entry(202),
        entry(200)
    );
    std::fs::write(&file, har).unwrap();

    let factory = Arc::new(HarFileResponseFactory::new(
        php2rs_compatibility_tools::value::path::from_path(&file),
    ));
    let client = MockHttpClient::with_factory(factory.into());
    let statuses = [(); 3].map(|()| {
        client
            .request("GET", b"https://symfony.com/poll", PhpArray::new())
            .and_then(|response| response.get_status_code())
    });
    std::fs::remove_file(&file).unwrap();

    assert_eq!([202, 200, 200], statuses.map(Result::unwrap));
}

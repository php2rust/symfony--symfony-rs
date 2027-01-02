//! JsonMockResponseTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f.
//!
//! Upstream: symfony/http-client Tests/Response/JsonMockResponseTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_client::{
    HttpClientInterface, JsonMockResponse, MockHttpClient, ResponseFactory,
};

use crate::php::{assoc, at, s, strings, upstream_fixture};

fn client(body: &Value, info: PhpArray) -> MockHttpClient {
    let response = JsonMockResponse::new(body, info).unwrap();
    MockHttpClient::with_factory(ResponseFactory::response(response))
}

fn content_type(headers: &PhpArray) -> String {
    strings(at(headers, "content-type"))[0].clone()
}

#[test]
fn testDefaults() {
    // `new JsonMockResponse()`: the body is `[]`.
    let client = client(&Value::Array(PhpArray::new()), PhpArray::new());
    let response = client
        .request("GET", b"https://symfony.com", PhpArray::new())
        .unwrap();

    assert_eq!(PhpArray::new(), response.to_array(true).unwrap());
    assert_eq!(
        "application/json",
        content_type(&response.get_headers(true).unwrap())
    );
}

#[test]
fn testInvalidBody() {
    let error = JsonMockResponse::new(&s(b"\xB1\x31"), PhpArray::new()).unwrap_err();

    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"),
        "{error}"
    );
    assert!(
        error.message().to_string().contains(
            "JSON encoding failed: Malformed UTF-8 characters, possibly incorrectly encoded"
        ),
        "{error}"
    );
}

#[test]
fn testJsonEncodeArray() {
    let data = assoc([("foo", s("bar")), ("ccc", Value::Int(123))]);
    let client = client(&Value::Array(data.clone()), PhpArray::new());
    let response = client
        .request("GET", b"https://symfony.com", PhpArray::new())
        .unwrap();

    assert_eq!(data, response.to_array(true).unwrap());
    assert_eq!(
        "application/json",
        content_type(&response.get_headers(true).unwrap())
    );
}

#[test]
fn testJsonEncodeString() {
    let client = client(&s("foobarccc"), PhpArray::new());
    let response = client
        .request("GET", b"https://symfony.com", PhpArray::new())
        .unwrap();

    assert_eq!(
        "\"foobarccc\"",
        response.get_content(true).unwrap().to_string()
    );
    assert_eq!(
        "application/json",
        content_type(&response.get_headers(true).unwrap())
    );
}

#[test]
fn testJsonEncodeFloat() {
    let data = assoc([
        ("foo", Value::Float(1.23)),
        ("ccc", Value::Float(1.0)),
        ("baz", Value::Float(10.0)),
    ]);
    let client = client(&Value::Array(data.clone()), PhpArray::new());
    let response = client
        .request("GET", b"https://symfony.com", PhpArray::new())
        .unwrap();

    let decoded = response.to_array(true).unwrap();
    // assertSame: the floats stay floats.
    for name in ["foo", "ccc", "baz"] {
        assert!(matches!(at(&decoded, name), Value::Float(_)), "{name}");
    }
    assert_eq!(data, decoded);
}

#[test]
fn testResponseHeaders() {
    // responseHeadersProvider()
    let cases: Vec<(&str, PhpArray)> = vec![
        ("application/json", PhpArray::new()),
        ("application/json", assoc([("x-foo", s("ccc"))])),
        (
            "application/problem+json",
            assoc([("content-type", s("application/problem+json"))]),
        ),
        (
            "application/problem+json",
            assoc([
                ("x-foo", s("ccc")),
                ("content-type", s("application/problem+json")),
            ]),
        ),
    ];
    for (expected_content_type, response_headers) in cases {
        let info = assoc([
            ("response_headers", Value::Array(response_headers)),
            ("http_code", Value::Int(201)),
        ]);
        let client = client(&Value::Array(assoc([("foo", s("bar"))])), info);
        let response = client
            .request("GET", b"https://symfony.com", PhpArray::new())
            .unwrap();

        assert_eq!(
            expected_content_type,
            content_type(&response.get_headers(true).unwrap())
        );
        assert_eq!(201, response.get_status_code().unwrap());
    }
}

#[test]
fn testFromFile() {
    let Some(path) = upstream_fixture("Response/Fixtures/response.json") else {
        return;
    };
    let response = JsonMockResponse::from_file(path.as_bytes(), PhpArray::new()).unwrap();
    let client = MockHttpClient::with_factory(ResponseFactory::response(response));
    let response = client
        .request("GET", b"https://symfony.com", PhpArray::new())
        .unwrap();

    assert_eq!(assoc([("foo", s("bar"))]), response.to_array(true).unwrap());
    assert_eq!(
        "application/json",
        content_type(&response.get_headers(true).unwrap())
    );
}

#[test]
fn testFromFileWithInvalidJson() {
    let Some(path) = upstream_fixture("Response/Fixtures/invalid_json.json") else {
        return;
    };
    let error = JsonMockResponse::from_file(path.as_bytes(), PhpArray::new()).unwrap_err();

    assert!(error.is_a("InvalidArgumentException"), "{error}");
    assert_eq!(
        format!("File \"{path}\" does not contain valid JSON."),
        error.message().to_string()
    );
}

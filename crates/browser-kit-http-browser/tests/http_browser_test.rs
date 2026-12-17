//! Port of Symfony\Component\BrowserKit\Tests\HttpBrowserTest.php: the
//! tests of its own. The `AbstractBrowserTest` tests it inherits run over
//! `TestHttpClient` (`abstract_browser_test`, mounted in `main.rs`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/HttpBrowserTest.php
//!
//! `createMock(HttpClientInterface::class)` with `expects($this->once())`
//! is [`RecordingClient`]: it keeps each call, and the test checks there
//! was one with the expected arguments. A body generator is the
//! [`BodyCallback`] that gives its pieces.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use symfony_browser_kit::{AbstractBrowser, RequestOptions};
use symfony_browser_kit_http_browser::HttpBrowser;
use symfony_http_client::contracts::{ResponseInterface, ResponseStream};
use symfony_http_client::http_client_trait::BodyCallback;
use symfony_http_client::{
    HttpClientInterface, MockHttpClient, MockResponse, ResponseFactory, Result as HttpResult,
};

use crate::{assert_equals, at};

/// `createStub(ResponseInterface::class)`: every method gives its return
/// type's default.
#[derive(Debug)]
struct StubResponse;

impl ResponseInterface for StubResponse {
    fn get_status_code(&self) -> HttpResult<i64> {
        Ok(0)
    }

    fn get_headers(&self, _throw: bool) -> HttpResult<PhpArray> {
        Ok(PhpArray::new())
    }

    fn get_content(&self, _throw: bool) -> HttpResult<PhpString> {
        Ok(PhpString::from(""))
    }

    fn to_array(&self, _throw: bool) -> HttpResult<PhpArray> {
        Ok(PhpArray::new())
    }

    fn cancel(&self) {}

    fn get_info(&self, _info_type: Option<&str>) -> Value {
        Value::Null
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn std::any::Any + Send + Sync> {
        self
    }
}

/// One `request($method, $url, $options)` call.
#[derive(Debug, Clone)]
struct Call {
    method: String,
    url: String,
    options: PhpArray,
}

/// `createMock(HttpClientInterface::class)` whose `request()` returns a
/// stub response.
#[derive(Debug, Default)]
struct RecordingClient {
    calls: Mutex<Vec<Call>>,
}

impl HttpClientInterface for RecordingClient {
    fn request(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> HttpResult<Arc<dyn ResponseInterface>> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Call {
                method: method.to_owned(),
                url: String::from_utf8_lossy(url).into_owned(),
                options,
            });
        Ok(Arc::new(StubResponse))
    }

    fn stream(
        &self,
        _responses: Vec<Arc<dyn ResponseInterface>>,
        _timeout: Option<f64>,
    ) -> ResponseStream {
        Box::new(std::iter::empty())
    }

    fn with_options(&self, _options: PhpArray) -> HttpResult<Self> {
        Ok(Self::default())
    }
}

type Browser = AbstractBrowser<HttpBrowser<RecordingClient>>;

/// `new HttpBrowser($client)` over a recording mock.
fn browser() -> Browser {
    HttpBrowser::browser(RecordingClient::default(), None, None)
}

/// `expects($this->once())->method('request')`: the one call.
fn the_call(browser: &Browser) -> Call {
    let calls = browser
        .client()
        .http_client()
        .calls
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(calls.len(), 1, "request() is called once");
    calls.into_iter().next().unwrap()
}

fn request(browser: &mut Browser, method: &str, uri: &str, options: RequestOptions) {
    browser.request(method, uri, options).unwrap();
}

/// `implode('', $options['headers'])`.
fn imploded_headers(options: &PhpArray) -> String {
    let Value::Array(headers) = at(options, "headers") else {
        panic!("headers is an array");
    };
    headers
        .values()
        .map(|v| String::from_utf8_lossy(v.to_php_string().unwrap().as_bytes()).into_owned())
        .collect()
}

/// `$options['body']` as a generator: `assertInstanceOf(\Generator::class)`,
/// then `implode('', iterator_to_array($options['body'], false))`.
fn generated_body(options: &PhpArray) -> String {
    let Value::Object(body) = at(options, "body") else {
        panic!("the body is a generator, got {:?}", at(options, "body"));
    };
    let body = body
        .as_ref()
        .downcast_ref::<BodyCallback>()
        .expect("the body is a generator");
    let mut all = Vec::new();
    loop {
        let piece = body.read(1024).unwrap();
        if piece.is_empty() {
            break;
        }
        all.extend_from_slice(&piece);
    }
    String::from_utf8_lossy(&all).into_owned()
}

/// `tempnam(sys_get_temp_dir(), 'http')` holding `data`.
fn upload_file(data: &str) -> String {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "http{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, data).unwrap();
    path.to_string_lossy().into_owned()
}

/// `getUploadedFile($name)`.
fn get_uploaded_file(name: &str) -> Value {
    Value::from(php_array![
        "tmp_name" => upload_file(&format!("{name}_content")),
        "name" => format!("{name}_name"),
    ])
}

fn with_files(parameters: PhpArray, files: PhpArray) -> RequestOptions {
    RequestOptions {
        parameters,
        files,
        ..RequestOptions::default()
    }
}

/// `expectClientToSendRequestWithFiles($client, $fileContents)`.
fn assert_sent_with_files(browser: &Browser, file_contents: &[&str]) {
    let call = the_call(browser);
    assert_eq!(call.method, "POST");
    assert_eq!(call.url, "http://example.com/");
    assert!(imploded_headers(&call.options).contains("Content-Type: multipart/form-data"));
    let body = generated_body(&call.options);
    for content in file_contents {
        assert!(body.contains(content), "{content:?} in {body:?}");
    }
}

/// `expectClientToNotSendRequestWithFiles($client, $fileContents)`.
fn assert_sent_without_files(browser: &Browser, file_contents: &[&str]) {
    let call = the_call(browser);
    assert_eq!(call.method, "POST");
    assert_eq!(call.url, "http://example.com/");
    assert!(imploded_headers(&call.options).contains("Content-Type: multipart/form-data"));
    let body = generated_body(&call.options);
    for content in file_contents {
        assert!(!body.contains(content), "{content:?} not in {body:?}");
    }
}

/// `$defaultHeaders + $extra`.
fn default_headers(extra: &PhpArray) -> PhpArray {
    let mut headers = php_array!["user-agent" => "Symfony BrowserKit", "host" => "example.com"];
    headers.union(extra);
    headers
}

/// The expected `$options`.
fn expected_options(extra_headers: &PhpArray, body: &str) -> PhpArray {
    php_array![
        "headers" => default_headers(extra_headers),
        "body" => body,
        "max_redirects" => 0,
    ]
}

fn json_server(key: &str) -> RequestOptions {
    RequestOptions {
        server: php_array![key => "application/json"],
        content: Some("[\"content\"]".into()),
        ..RequestOptions::default()
    }
}

/// `validContentTypes()`.
#[rstest]
#[case::get_head(
    "GET", "http://example.com/",
    with_files(php_array!["key" => "value"], PhpArray::new()),
    expected_options(&PhpArray::new(), "")
)]
#[case::empty_form(
    "POST",
    "http://example.com/",
    RequestOptions::default(),
    expected_options(&PhpArray::new(), "")
)]
#[case::form(
    "POST", "http://example.com/",
    with_files(php_array!["key" => "value", "key2" => "value"], PhpArray::new()),
    expected_options(
        &php_array!["Content-Type" => "application/x-www-form-urlencoded"],
        "key=value&key2=value"
    )
)]
#[case::content(
    "POST", "http://example.com/",
    RequestOptions { content: Some("content".into()), ..RequestOptions::default() },
    expected_options(
        &php_array![
            0_i64 => "Content-Type: text/plain; charset=utf-8",
            1_i64 => "Content-Transfer-Encoding: 8bit",
        ],
        "content"
    )
)]
#[case::post_json(
    "POST", "http://example.com/",
    json_server("CONTENT_TYPE"),
    expected_options(&php_array!["content-type" => "application/json"], "[\"content\"]")
)]
#[case::custom_header_with_http_prefix(
    "PUT", "http://example.com/",
    json_server("HTTP_CONTENT_TYPE"),
    expected_options(&php_array!["content-type" => "application/json"], "[\"content\"]")
)]
#[case::modify_notation_of_custom_header_with_http_prefix(
    "PUT", "http://example.com/",
    json_server("HTTP_Content-Type"),
    expected_options(&php_array!["content-type" => "application/json"], "[\"content\"]")
)]
#[case::modify_notation_of_custom_header(
    "PUT", "http://example.com/",
    json_server("Content-Type"),
    expected_options(&php_array!["content-type" => "application/json"], "[\"content\"]")
)]
#[case::get_json(
    "GET", "http://example.com/jsonrpc",
    json_server("CONTENT_TYPE"),
    expected_options(&php_array!["content-type" => "application/json"], "[\"content\"]")
)]
#[case::head_json(
    "HEAD", "http://example.com/jsonrpc",
    json_server("CONTENT_TYPE"),
    expected_options(&php_array!["content-type" => "application/json"], "[\"content\"]")
)]
fn testRequestHeaders(
    #[case] method: &str,
    #[case] uri: &str,
    #[case] options: RequestOptions,
    #[case] expected: PhpArray,
) {
    let mut browser = browser();
    request(&mut browser, method, uri, options);
    let call = the_call(&browser);
    assert_eq!((call.method.as_str(), call.url.as_str()), (method, uri));
    assert_equals(&expected, &call.options);
}

#[test]
fn testMultiPartRequestWithSingleFile() {
    let mut browser = browser();
    let path = upload_file("my_file");
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            php_array!["foo" => php_array!["bar" => "foo2"]],
            php_array!["foo" => php_array!["file" => php_array!["tmp_name" => path, "name" => "foo"]]],
        ),
    );

    let call = the_call(&browser);
    assert_eq!(call.method, "POST");
    assert_eq!(call.url, "http://example.com/");
    assert!(imploded_headers(&call.options).contains("Content-Type: multipart/form-data"));
    let values = generated_body(&call.options);
    assert!(values.contains("name=\"foo[file]\""));
    assert!(values.contains("my_file"));
    assert!(values.contains("name=\"foo[bar]\""));
    assert!(values.contains("foo2"));
}

#[test]
fn testMultiPartRequestWithNormalFlatArray() {
    let mut browser = browser();
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            PhpArray::new(),
            php_array!["file1" => get_uploaded_file("file1"), "file2" => get_uploaded_file("file2")],
        ),
    );
    assert_sent_with_files(&browser, &["file1_content", "file2_content"]);
}

#[test]
fn testMultiPartRequestWithNormalNestedArray() {
    let mut browser = browser();
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            PhpArray::new(),
            php_array![
                "level1" => php_array![
                    "level2" => php_array![
                        "file1" => get_uploaded_file("file1"),
                        "file2" => get_uploaded_file("file2"),
                    ],
                ],
            ],
        ),
    );
    assert_sent_with_files(&browser, &["file1_content", "file2_content"]);
}

#[test]
fn testMultiPartRequestWithBracketedArray() {
    let mut browser = browser();
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            PhpArray::new(),
            php_array![
                "form[file1]" => get_uploaded_file("file1"),
                "form[file2]" => get_uploaded_file("file2"),
            ],
        ),
    );
    assert_sent_with_files(&browser, &["file1_content", "file2_content"]);
}

#[test]
fn testMultiPartRequestWithInvalidItem() {
    let mut browser = browser();
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            PhpArray::new(),
            php_array!["file1" => get_uploaded_file("file1"), "file2" => "INVALID"],
        ),
    );
    assert_sent_with_files(&browser, &["file1_content"]);
}

#[test]
fn testMultiPartRequestWithAdditionalParameters() {
    let mut browser = browser();
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            php_array!["bar" => "baz"],
            php_array!["file1" => get_uploaded_file("file1")],
        ),
    );
    assert_sent_with_files(&browser, &["file1_content", "baz"]);
}

#[test]
fn testMultiPartRequestWithAdditionalParametersOfTheSameName() {
    let mut browser = browser();
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            php_array!["file1" => "baz"],
            php_array!["file1" => get_uploaded_file("file1")],
        ),
    );
    assert_sent_without_files(&browser, &["baz"]);
}

/// `forwardSlashesRequestPathProvider()`.
#[rstest]
#[case::one_slash("/")]
#[case::two_slashes("//")]
#[case::multiple_slashes("////")]
fn testMultipleForwardSlashesRequestPath(#[case] request_path: &str) {
    let mut browser = browser();
    request(&mut browser, "GET", request_path, RequestOptions::default());
    let call = the_call(&browser);
    assert_eq!(
        (call.method.as_str(), call.url.as_str()),
        ("GET", format!("http://localhost{request_path}").as_str())
    );
}

/// What the `MockHttpClient` callback of `testEmptyUpload` saw.
#[derive(Debug, Default)]
struct Seen {
    method: String,
    url: String,
    content_type: String,
    body: Vec<u8>,
}

#[test]
fn testEmptyUpload() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let record = Arc::clone(&seen);
    let client = MockHttpClient::new(
        ResponseFactory::callback(move |method, url, options| {
            let Value::Array(normalized) = at(options, "normalized_headers") else {
                panic!("normalized_headers is an array");
            };
            let Value::Array(content_type) = at(normalized, "content-type") else {
                panic!("a content-type header");
            };
            let content_type = content_type
                .get(&Key::Int(0))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            let Value::Object(body) = at(options, "body") else {
                panic!("the body is a closure");
            };
            let body = body.as_ref().downcast_ref::<BodyCallback>().unwrap();
            let mut all = Vec::new();
            loop {
                let data = body.read(1024)?;
                if data.is_empty() {
                    break;
                }
                all.extend_from_slice(&data);
            }
            *record.lock().unwrap_or_else(PoisonError::into_inner) = Seen {
                method: method.to_owned(),
                url: String::from_utf8_lossy(url).into_owned(),
                content_type: String::from_utf8_lossy(content_type.as_bytes()).into_owned(),
                body: all,
            };
            Ok(MockResponse::new("", PhpArray::new()).into())
        }),
        None,
    );

    let mut browser = HttpBrowser::browser(client, None, None);
    browser
        .request(
            "POST",
            "/",
            with_files(
                PhpArray::new(),
                php_array!["file" => php_array!["tmp_name" => "", "name" => "file"]],
            ),
        )
        .unwrap();

    let seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(seen.method, "POST");
    assert_eq!(seen.url, "http://localhost/");
    assert!(
        seen.content_type
            .starts_with("Content-Type: multipart/form-data; boundary="),
        "{}",
        seen.content_type
    );

    // assertStringMatchesFormat(): `%s` is the boundary, the same on both
    // lines.
    let body = String::from_utf8_lossy(&seen.body);
    let boundary = body
        .strip_prefix("--")
        .and_then(|rest| rest.split("\r\n").next())
        .unwrap_or_default();
    let expected = format!(
        "--{boundary}\r\nContent-Type: application/octet-stream\r\nContent-Transfer-Encoding: 8bit\r\nContent-Disposition: form-data; name=\"file\"; filename=\"\"\r\n\r\n\r\n--{boundary}--\r\n"
    );
    assert!(!boundary.is_empty(), "a boundary in {body:?}");
    assert_eq!(body, expected);
}

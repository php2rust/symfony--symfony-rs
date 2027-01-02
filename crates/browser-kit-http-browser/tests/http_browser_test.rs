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

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_browser_kit_http_browser::HttpBrowser;
use rstest::rstest;
use symfony_browser_kit::{AbstractBrowser, Cookie, RequestOptions};
use symfony_http_client::contracts::{ResponseInterface, ResponseStream};
use symfony_http_client::http_client_trait::BodyCallback;
use symfony_http_client::{
    HttpClientInterface, MockHttpClient, MockResponse, ResponseFactory, Result as HttpResult,
};
use symfony_http_foundation::uploaded_file::UploadedFile;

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

/// The options of each request a `MockHttpClient` got, by URL.
type Sent = Arc<Mutex<Vec<(String, PhpArray)>>>;

/// `new HttpBrowser(new MockHttpClient(...))`: the nth request gets the
/// nth list of response headers (a 302 when it has a `Location`).
fn mock_browser(
    responses: &[&[&str]],
    default_options: PhpArray,
) -> (AbstractBrowser<HttpBrowser<MockHttpClient>>, Sent) {
    let sent = Sent::default();
    let record = Arc::clone(&sent);
    let responses: Vec<Vec<String>> = responses
        .iter()
        .map(|headers| headers.iter().map(|&header| header.to_owned()).collect())
        .collect();
    let client = MockHttpClient::new(
        ResponseFactory::callback(move |_, url, options| {
            let mut sent = record.lock().unwrap_or_else(PoisonError::into_inner);
            let headers = responses.get(sent.len()).cloned().unwrap_or_default();
            let mut options = options.clone();
            if matches!(options.get(&Key::from("body")), Some(Value::Object(_))) {
                // a generator is read once: here, as upstream's callback does
                let body = generated_body(&options);
                options.insert("body", Value::from(body));
            }
            sent.push((String::from_utf8_lossy(url).into_owned(), options));
            let mut info = PhpArray::new();
            if headers.iter().any(|header| header.starts_with("Location:")) {
                info.insert("http_code", Value::Int(302));
            }
            let headers: PhpArray = (0_i64..)
                .zip(headers)
                .map(|(i, header)| (Key::Int(i), Value::from(header)))
                .collect();
            info.insert("response_headers", Value::Array(headers));
            Ok(MockResponse::new("", info).into())
        }),
        None,
    )
    .with_options(default_options)
    .unwrap();
    (HttpBrowser::browser(client, None, None), sent)
}

/// `$options['normalized_headers'][$name] ?? []`, joined.
fn normalized_header(options: &PhpArray, name: &str) -> Option<String> {
    let Value::Array(headers) = at(options, "normalized_headers") else {
        panic!("normalized_headers is an array");
    };
    match headers.get(&Key::from(name)) {
        Some(Value::Array(lines)) if !lines.is_empty() => Some(
            lines
                .iter()
                .filter_map(|(_, line)| line.to_php_string())
                .map(|line| String::from_utf8_lossy(line.as_bytes()).into_owned())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        _ => None,
    }
}

fn sent_header(sent: &Sent, at: usize, name: &str) -> Option<String> {
    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
    normalized_header(&sent[at].1, name)
}

fn get(browser: &mut AbstractBrowser<HttpBrowser<MockHttpClient>>, uri: &str) {
    browser
        .request("GET", uri, RequestOptions::default())
        .unwrap();
}

#[test]
fn testDoesNotReplayCookiesExpiredAtTheUnixEpochAfterRedirect() {
    let (mut browser, sent) = mock_browser(
        &[&[
            "Location: https://example.com/next",
            "Set-Cookie: sid=value; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/",
        ]],
        PhpArray::new(),
    );
    browser
        .get_cookie_jar()
        .update_from_set_cookie(&["sid=old".to_owned()], Some("https://example.com/"));
    get(&mut browser, "https://example.com/");

    assert_eq!(
        sent_header(&sent, 0, "cookie").as_deref(),
        Some("cookie: sid=old")
    );
    assert_eq!(sent_header(&sent, 1, "cookie"), None);
}

#[test]
fn testCookieDomainsWithNullBytesDoNotThrow() {
    let (mut browser, sent) = mock_browser(
        &[&["Set-Cookie: sid=value; Domain=[x:\0y]"]],
        PhpArray::new(),
    );
    get(&mut browser, "https://[::1]/");
    get(&mut browser, "https://[::1]/");

    assert_eq!(sent_header(&sent, 1, "cookie"), None);
}

#[test]
fn testReplaysCookiesAfterRedirectToEquivalentIpv6Host() {
    let (mut browser, sent) = mock_browser(
        &[&[
            "Location: https://[::1]/next",
            "Set-Cookie: sid=value; Path=/",
        ]],
        PhpArray::new(),
    );
    get(&mut browser, "https://[0:0:0:0:0:0:0:1]/");

    assert_eq!(
        sent_header(&sent, 1, "cookie").as_deref(),
        Some("cookie: sid=value")
    );
}

#[test]
fn testUrlsAreNotUriTemplates() {
    let (mut browser, sent) = mock_browser(
        &[&["Location: https://example.org/{secret}"]],
        PhpArray::new(),
    );
    get(&mut browser, "https://example.com/?token={secret}");

    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
    let urls: Vec<&str> = sent.iter().map(|(url, _)| url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://example.com/?token=%7Bsecret%7D",
            "https://example.org/%7Bsecret%7D"
        ]
    );
}

#[test]
fn testMultiPartRequestWithInvalidItemFirst() {
    let mut browser = browser();
    let files = php_array!["file1" => "INVALID", "file2" => get_uploaded_file("file2")];
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(PhpArray::new(), files),
    );
    assert_sent_with_files(&browser, &["file2_content"]);
}

fn uploaded_object(path: &str, name: &str, mime_type: Option<&str>, error: i64) -> Value {
    let file = UploadedFile::new(path, name, mime_type.map(Into::into), Some(error), false);
    Value::Object(Arc::new(file.unwrap()))
}

#[test]
fn testMultiPartRequestWithUploadedFileObject() {
    let mut browser = browser();
    let file = uploaded_object(
        &upload_file("file1_content"),
        "file1_name",
        Some("text/csv"),
        0,
    );
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(
            PhpArray::new(),
            php_array!["foo" => php_array!["file" => file]],
        ),
    );
    assert_sent_with_files(
        &browser,
        &[
            "Content-Type: text/csv",
            "name=\"foo[file]\"; filename=\"file1_name\"",
            "file1_content",
        ],
    );
}

#[test]
fn testEmptyUploadWithUploadedFileObject() {
    let mut browser = browser();
    // UPLOAD_ERR_NO_FILE
    let file = uploaded_object("", "file", None, 4);
    request(
        &mut browser,
        "POST",
        "http://example.com/",
        with_files(PhpArray::new(), php_array!["file" => file]),
    );
    assert_sent_with_files(&browser, &["name=\"file\"; filename=\"\""]);
}

#[test]
fn testMultiPartRequestSendsContentLength() {
    let (mut browser, sent) = mock_browser(&[], PhpArray::new());
    browser
        .request(
            "POST",
            "/",
            with_files(
                php_array!["foo" => "bar"],
                php_array!["file1" => get_uploaded_file("file1")],
            ),
        )
        .unwrap();

    let length = sent_header(&sent, 0, "content-length");
    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
    let Value::String(body) = at(&sent[0].1, "body") else {
        panic!("the generated body");
    };
    let body = String::from_utf8_lossy(body.as_bytes()).into_owned();
    assert_eq!(length, Some(format!("Content-Length: {}", body.len())));
    assert!(body.contains("file1_content"), "{body:?}");
}

/// `provideDefaultCredentials()`.
#[rstest]
#[case::auth_bearer(php_array!["auth_bearer" => "foo"], "authorization")]
#[case::auth_basic(php_array!["auth_basic" => php_array![0 => "foo", 1 => "bar"]], "authorization")]
#[case::authorization_header(php_array!["headers" => php_array!["Authorization" => "Bearer foo"]], "authorization")]
#[case::cookie_header(php_array!["headers" => php_array!["Cookie" => "foo=bar"]], "cookie")]
fn testRedirectToAnotherOriginDropsTheDefaultCredentialsOfTheClient(
    #[case] default_options: PhpArray,
    #[case] header: &str,
) {
    let (mut browser, sent) = mock_browser(
        &[
            &["Location: http://example.org/a"],
            &["Location: /b"],
            &["Location: http://example.com/c"],
        ],
        default_options,
    );
    get(&mut browser, "http://example.com/");
    get(&mut browser, "http://example.org/");

    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
    let credentials: Vec<(&str, bool)> = sent
        .iter()
        .map(|(url, options)| (url.as_str(), normalized_header(options, header).is_some()))
        .collect();
    assert_eq!(
        credentials,
        [
            ("http://example.com/", true),
            ("http://example.org/a", false),
            ("http://example.org/b", false),
            ("http://example.com/c", true),
            ("http://example.org/", true),
        ]
    );
}

#[test]
fn testRequestAfterAFailedRedirectGetsTheDefaultCredentialsOfTheClient() {
    let (mut browser, sent) = mock_browser(
        &[
            &["Location: /redirected"],
            &["Location: /redirected"],
            &["Location: /redirected"],
        ],
        php_array!["auth_bearer" => "foo"],
    );
    browser.set_max_redirects(1);

    browser
        .request("GET", "http://example.com/", RequestOptions::default())
        .expect_err("The maximum number of redirections should be reached.");

    get(&mut browser, "http://example.org/");

    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
    let (url, options) = sent.last().unwrap();
    assert_eq!(url, "http://example.org/");
    assert!(normalized_header(options, "authorization").is_some());
}

/// `provideServerCredentials()`.
#[rstest]
#[case::authorization("HTTP_AUTHORIZATION", "authorization")]
#[case::cookie("HTTP_COOKIE", "cookie")]
fn testRedirectToAnotherOriginDropsTheCredentialsOfTheBrowser(
    #[case] server_parameter: &str,
    #[case] header: &str,
) {
    let (mut browser, sent) = mock_browser(
        &[
            &["Location: http://example.org/a"],
            &["Location: /b"],
            &["Location: http://example.com/c"],
        ],
        PhpArray::new(),
    );
    browser.set_server_parameter(server_parameter, "foo");
    get(&mut browser, "http://example.com/");
    get(&mut browser, "http://example.org/");

    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
    let credentials: Vec<(&str, bool)> = sent
        .iter()
        .map(|(url, options)| (url.as_str(), normalized_header(options, header).is_some()))
        .collect();
    assert_eq!(
        credentials,
        [
            ("http://example.com/", true),
            ("http://example.org/a", false),
            ("http://example.org/b", false),
            ("http://example.com/c", true),
            ("http://example.org/", true),
        ]
    );
}

#[test]
fn testRedirectToAnotherOriginSendsTheCookiesOfTheJarForThatOrigin() {
    let (mut browser, sent) = mock_browser(&[&["Location: http://example.org/"]], PhpArray::new());
    browser.set_server_parameter("HTTP_COOKIE", "foo=bar");
    let cookie = Cookie::with(
        "baz",
        Some("qux"),
        None,
        Some("/"),
        "example.org",
        false,
        true,
        false,
        None,
    );
    browser.get_cookie_jar().set(cookie.unwrap());
    get(&mut browser, "http://example.com/");

    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
    let cookies: Vec<(&str, Option<String>)> = sent
        .iter()
        .map(|(url, options)| (url.as_str(), normalized_header(options, "cookie")))
        .collect();
    assert_eq!(
        cookies,
        [
            ("http://example.com/", Some("cookie: foo=bar".to_owned())),
            ("http://example.org/", Some("cookie: baz=qux".to_owned())),
        ]
    );
}

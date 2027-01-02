//! Port of symfony/http-kernel HttpClientKernelTest.php (the kernel lives
//! in this crate, feature `http-kernel`). The PHPUnit mock client is a
//! client that records its calls; the stub response answers 200, no
//! headers and an empty body, as PHPUnit's stub does. What a response sends
//! is read from the recorded `php::Output` calls (PHP's `ob_start()`).
//!
//! Upstream: symfony/http-kernel Tests/HttpClientKernelTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::handle::Handle;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_client::contracts::{
    HttpClientInterface, Response, ResponseInterface, ResponseStream,
};
use php2rs_rustfony_http_client::exception::{Exception, Result};
use php2rs_rustfony_http_client::http_client_kernel::HttpClientKernel;
use php2rs_rustfony_http_client::http_client_trait::BodyCallback;
use php2rs_rustfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use php2rs_rustfony_http_client::response::mock_response::{MockBody, MockResponse};
use rstest::rstest;
use symfony_http_foundation::php::{Globals, OutputCall, set_globals, with_output};
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::response::Response as HttpResponse;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{Throwable, message_of};
use symfony_http_kernel::http_kernel::HttpKernelInterface;

/// `$this->createStub(ResponseInterface::class)` with `getStatusCode()`
/// returning 200.
#[derive(Debug)]
struct StubResponse;

impl ResponseInterface for StubResponse {
    fn get_status_code(&self) -> Result<i64> {
        Ok(200)
    }

    fn get_headers(&self, _: bool) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn get_content(&self, _: bool) -> Result<PhpString> {
        Ok(PhpString::from(""))
    }

    fn to_array(&self, _: bool) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn cancel(&self) {}

    fn get_info(&self, _: Option<&str>) -> Value {
        Value::Null
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }
}

/// `$this->createMock(HttpClientInterface::class)`: records each
/// `request()` call.
#[derive(Default)]
struct MockClient {
    calls: Mutex<Vec<(String, Vec<u8>, PhpArray)>>,
}

impl HttpClientInterface for MockClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_owned(), url.to_vec(), options));
        Ok(Arc::new(StubResponse))
    }

    fn stream(&self, _: Vec<Response>, _: Option<f64>) -> ResponseStream {
        Box::new(std::iter::empty())
    }

    fn with_options(&self, _: PhpArray) -> Result<Self> {
        Ok(Self::default())
    }
}

#[test]
fn testHandlePassesMaxRedirectsHttpClientOption() {
    let mut request = Request::default();
    let mut client_options = PhpArray::new();
    client_options.insert("max_redirects", Value::Int(50));
    request
        .attributes_mut()
        .set("http_client_options", Value::Array(client_options));
    let expected_method = request.get_method().unwrap();
    let expected_uri = request.get_uri().unwrap();
    let request = Handle::new(request);

    let client = Arc::new(MockClient::default());
    let kernel = HttpClientKernel::new(Some(Arc::clone(&client) as _)).unwrap();
    kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();

    let calls = client.calls.lock().unwrap();
    assert_eq!(1, calls.len(), "request() is called once");
    let (method, uri, options) = &calls[0];
    assert_eq!(expected_method.as_bytes(), method.as_bytes());
    assert_eq!(expected_uri.as_bytes(), uri.as_slice());
    assert_eq!(Some(&Value::Int(50)), options.get(&"max_redirects".into()));
}

fn handle(
    mock: Arc<MockResponse>,
    attributes: PhpArray,
    catch: bool,
) -> std::result::Result<ResponseHandle, Throwable> {
    let mut request = Request::create("https://example.com/").unwrap();
    request.attributes_mut().add(attributes);
    let client = MockHttpClient::with_factory(ResponseFactory::response(mock));
    HttpClientKernel::new(Some(Arc::new(client)))
        .unwrap()
        .handle(
            &Handle::new(request),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
            catch,
        )
}

fn header(response: &HttpResponse, name: &str) -> Option<String> {
    response
        .headers()
        .get(name, None)
        .map(|value| value.to_string_lossy().into_owned())
}

/// What `sendContent()` writes, and its result.
fn send(response: &ResponseHandle) -> (String, std::result::Result<(), Throwable>) {
    set_globals(Globals::default());
    with_output(|output| output.calls.clear());
    let result = response.with_mut(|response| response.send_content().map(|_| ()));
    let text = with_output(|output| {
        output
            .calls
            .iter()
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    });
    (text, result)
}

fn send_content(response: &ResponseHandle) -> String {
    let (output, result) = send(response);
    result.unwrap();
    output
}

/// A response with `Incremental: ?1` and pieces of content.
fn incremental(body: impl Into<MockBody>) -> Arc<MockResponse> {
    MockResponse::new(
        body,
        php_array! { "response_headers" => php_array! { "Incremental" => "?1" } },
    )
}

#[rstest]
#[case("?1")]
#[case("?1;a=b")]
#[case("?1;a;b=?0")]
#[case(r#"?1;a="x,y";b="\"\\""#)]
#[case("?1; a=-12.345;b=123456789012345;c=tok/en:x;d=:aGk=:")]
#[case(r#"?1;a=@1700000000;b=%"caf%c3%a9""#)]
fn testHandleStreamsIncrementalResponse(#[case] incremental: &str) {
    let mock = MockResponse::new(
        MockBody::pieces(["foo", "bar"]),
        php_array! {
            "http_code" => 201,
            "response_headers" => php_array! {
                "Cache-Control" => "max-age=60",
                "Incremental" => incremental,
                "X-Body-File" => "/etc/passwd",
                "X-Body-Eval" => "ESI",
                "X-Content-Digest" => "en0123",
            },
        },
    );

    let response = handle(mock, PhpArray::new(), true).unwrap();

    response.with(|response| {
        assert!(response.stream().is_some());
        assert_eq!(201, response.get_status_code());
        assert_eq!(
            Some("max-age=60".to_owned()),
            header(response, "Cache-Control")
        );
        assert_eq!(
            Some(incremental.to_owned()),
            header(response, "Incremental")
        );
        assert!(!response.headers().has("X-Body-File"));
        assert!(!response.headers().has("X-Body-Eval"));
        assert!(!response.headers().has("X-Content-Digest"));
    });
    assert_eq!("foobar", send_content(&response));
}

#[rstest]
#[case::absent(&[])]
#[case::boolean_false(&["?0"])]
#[case::integer(&["1"])]
#[case::token(&["true"])]
#[case::longer_integer(&["?10"])]
#[case::space_before_parameters(&["?1 ;a"])]
#[case::list(&["?1, ?1"])]
#[case::empty_parameter(&["?1;"])]
#[case::missing_parameter_key(&["?1;=x"])]
#[case::uppercase_parameter_key(&["?1;A"])]
#[case::missing_parameter_value(&["?1;a="])]
#[case::unterminated_string(&["?1;a=\"x"])]
#[case::decimal_with_four_fractional_digits(&["?1;a=1.2345"])]
#[case::uppercase_percent_encoding(&["?1;a=%\"%C3%A9\""])]
#[case::several_field_lines(&["?1", "?1"])]
fn testHandleBuffersNonIncrementalResponse(#[case] incremental: &[&str]) {
    let mut headers = php_array! { "Cache-Control" => "max-age=60" };
    if !incremental.is_empty() {
        headers.insert(
            "Incremental",
            Value::Array(PhpArray::list(
                incremental.iter().map(|value| Value::string(*value)),
            )),
        );
    }
    let mock = MockResponse::new(
        MockBody::pieces(["foo", "bar"]),
        php_array! { "http_code" => 201, "response_headers" => headers },
    );

    let response = handle(mock, PhpArray::new(), true).unwrap();

    response.with(|response| {
        assert!(response.stream().is_none());
        assert_eq!(201, response.get_status_code());
        assert_eq!(
            Some("max-age=60".to_owned()),
            header(response, "Cache-Control")
        );
        assert_eq!(Some(&PhpString::from("foobar")), response.get_content());
    });
}

#[test]
fn testHandleDisablesBufferingOfIncrementalResponses() {
    let mock = incremental("foo");

    handle(mock.clone(), PhpArray::new(), true).unwrap();

    let options = mock.get_request_options();
    let buffer = options.get(&Key::from("buffer")).unwrap();
    let call = |headers: PhpArray| {
        php2rs_rustfony_http_client::callback::call(buffer, &[Value::Array(headers)]).unwrap()
    };
    let field = |value: &str| {
        php_array! { "incremental" => PhpArray::list([Value::string(value)]) }
    };
    assert_eq!(Value::Bool(false), call(field("?1")));
    assert_eq!(Value::Bool(true), call(field("?0")));
    assert_eq!(Value::Bool(true), call(PhpArray::new()));
}

#[test]
fn testHandleKeepsBufferOption() {
    let mock = incremental("foo");
    let options = php_array! { "http_client_options" => php_array! { "buffer" => true } };

    handle(mock.clone(), options, true).unwrap();

    assert_eq!(
        Some(&Value::Bool(true)),
        mock.get_request_options().get(&Key::from("buffer"))
    );
}

#[test]
fn testHandleReadsIncrementalBodyWhenSent() {
    let pieces = [
        Ok(b"foo".to_vec()),
        Err(Exception::transport("Connection reset.")),
    ];
    let mock = incremental(MockBody::iter(pieces.into_iter()));

    let response = handle(mock, PhpArray::new(), true).unwrap();

    let (output, result) = send(&response);
    let e = result.unwrap_err();
    assert!(
        e.downcast_ref::<Exception>().is_some_and(
            |e| e.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException")
        )
    );
    assert_eq!(
        "Connection reset.",
        message_of(e.as_ref()).to_string_lossy()
    );

    assert_eq!("foo", output);
}

#[test]
fn testHandleWaitsForIncrementalBodyAcrossIdleTimeouts() {
    let mock = incremental(MockBody::pieces(["foo", "", "bar"]));

    let response = handle(mock, PhpArray::new(), true).unwrap();

    assert_eq!("foobar", send_content(&response));
}

#[test]
fn testHandleThrowsOnIncrementalErrorResponseWhenNotCatching() {
    let mock = MockResponse::new(
        "foo",
        php_array! {
            "http_code" => 500,
            "response_headers" => php_array! { "Incremental" => "?1" },
        },
    );

    let e = handle(mock, PhpArray::new(), false).unwrap_err();

    assert!(
        e.downcast_ref::<Exception>()
            .is_some_and(|e| e.is_a("Symfony\\Component\\HttpClient\\Exception\\ServerException"))
    );
}

#[test]
fn testHandleForwardsABodyMadeOfZero() {
    let request = Request::create_with(
        "http://localhost/",
        Create {
            method: Some(PhpString::from("POST")),
            server: php_array! { "CONTENT_TYPE" => "application/json" },
            content: Content::from("0"),
            ..Create::default()
        },
    )
    .unwrap();

    let client = Arc::new(MockClient::default());
    let kernel = HttpClientKernel::new(Some(Arc::clone(&client) as _)).unwrap();
    kernel
        .handle(
            &Handle::new(request),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
            true,
        )
        .unwrap();

    let calls = client.calls.lock().unwrap();
    assert_eq!(1, calls.len(), "request() is called once");
    let body = calls[0].2.get(&Key::from("body")).unwrap().as_object();
    let body = body
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .expect("a body that streams");
    assert_eq!(b"0".to_vec(), body.read(16_384).unwrap());
}

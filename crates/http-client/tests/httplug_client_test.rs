//! The tests of HttplugClientTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f.
//!
//! `new HttplugClient($client)` is [`HttplugClient::new`]; the factory is
//! Nyholm's. A promise's response is a [`Psr7ResponseObject`] of a Nyholm
//! response. PHP closures that capture by reference capture an
//! `Arc<AtomicBool>`; the callbacks that use `$client` hold it in an
//! `Arc`. `expectException(NetworkException::class)` matches the
//! [`HttplugException`] variant, or the rejection's class.
//! `#[RequiresFunction('ob_gzhandler')]`: the function is there (the test
//! server compresses).
//!
//! Upstream: symfony/http-client Tests/HttplugClientTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use guzzle_promises::FulfilledPromise as GuzzleFulfilledPromise;
use guzzle_promises::promise_interface::{PromiseInterface as _, callback as guzzle_callback};
use nyholm_psr7::Response as NyholmResponse;
use php_http_httplug::{HttpAsyncClient, NetworkException};
use php_http_promise::{
    FULFILLED, FulfilledPromise, PENDING, Promise as _, REJECTED, Throws, callback,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_client::internal::httplug_wait_loop::Psr7ResponseObject;
use php2rs_rustfony_http_client::uri_template_http_client::Expander;
use php2rs_rustfony_http_client::{
    Exception, HttplugClient, HttplugException, MockHttpClient, MockResponse, NativeHttpClient,
    ResponseFactory, Returned, UriTemplateHttpClient,
};
use psr_http_client::ClientInterface;
use psr_http_factory::{RequestFactoryInterface, StreamFactoryInterface};
use psr_http_message::{MessageInterface, ResponseInterface as _, StreamInterface as _};
use rstest::rstest;

use crate::http_client_test_case::{port_8058, set_up};
use crate::recorder::Log;
use crate::shutdown_clients::forwards_the_shutdown_flag;
use crate::unknown_size_stream::UnknownSizeStream;

fn native() -> NativeHttpClient {
    NativeHttpClient::new(PhpArray::new(), 6).unwrap()
}

fn json(body: &PhpString) -> serde_json::Value {
    serde_json::from_slice(body.as_bytes()).unwrap()
}

fn response(value: &Value) -> &NyholmResponse {
    Psr7ResponseObject::<NyholmResponse>::of(value).unwrap()
}

fn flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

fn set(flag: &AtomicBool) {
    flag.store(true, Ordering::SeqCst);
}

fn is_set(flag: &AtomicBool) -> bool {
    flag.load(Ordering::SeqCst)
}

/// `static function (ResponseInterface $response) use (&$called) { $called
/// = true; return $response; }`.
fn on_success(called: &Arc<AtomicBool>) -> php_http_promise::Callback {
    let called = Arc::clone(called);
    callback(move |response| {
        set(&called);
        Ok(response)
    })
}

/// `static function (\Exception $exception) use (&$called) { $called =
/// true; throw $exception; }`.
fn on_failure(called: &Arc<AtomicBool>) -> php_http_promise::Callback {
    let called = Arc::clone(called);
    callback(move |exception| -> Throws<Value> {
        set(&called);
        Err(exception)
    })
}

#[test]
fn testSendRequest() {
    let _guard = set_up();
    let client = HttplugClient::new(native());

    let response = client
        .send_request(
            &client
                .create_request(b"GET", "http://localhost:8057".into())
                .unwrap(),
        )
        .unwrap();

    assert_eq!(200, response.get_status_code());
    assert_eq!(
        b"application/json".as_slice(),
        response.get_header_line(b"content-type").as_bytes()
    );

    let body = json(&response.get_body().to_php_string().unwrap());

    assert_eq!("HTTP/1.1", body["SERVER_PROTOCOL"]);
}

#[test]
fn testSendAsyncRequest() {
    let _guard = set_up();
    let client = HttplugClient::new(native());

    let promise = client
        .send_async_request(
            &client
                .create_request(b"GET", "http://localhost:8057".into())
                .unwrap(),
        )
        .unwrap();
    let success_callable_called = flag();
    let failure_callable_called = flag();
    promise
        .then(
            Some(on_success(&success_callable_called)),
            Some(on_failure(&failure_callable_called)),
        )
        .unwrap();

    assert_eq!(PENDING, promise.get_state().as_str());

    let value = promise.wait(true).unwrap();
    assert!(
        is_set(&success_callable_called),
        "$promise->then() was never called."
    );
    assert!(
        !is_set(&failure_callable_called),
        "Failure callable should not be called when request is successful."
    );
    assert_eq!(FULFILLED, promise.get_state().as_str());

    let response = response(&value);
    assert_eq!(200, response.get_status_code());
    assert_eq!(
        b"application/json".as_slice(),
        response.get_header_line(b"content-type").as_bytes()
    );

    let body = json(&response.get_body().to_php_string().unwrap());

    assert_eq!("HTTP/1.1", body["SERVER_PROTOCOL"]);
}

#[test]
fn testWait() {
    let _guard = set_up();
    let client = HttplugClient::new(native());

    let success_callable_called = flag();
    let failure_callable_called = flag();
    client
        .send_async_request(
            &client
                .create_request(b"GET", "http://localhost:8057/timeout-body".into())
                .unwrap(),
        )
        .unwrap()
        .then(
            Some(on_success(&success_callable_called)),
            Some(on_failure(&failure_callable_called)),
        )
        .unwrap();

    client.wait(Some(0.0), None).unwrap();
    assert!(
        !is_set(&success_callable_called),
        "$promise->then() should not be called yet."
    );

    client.wait(None, None).unwrap();
    assert!(
        is_set(&success_callable_called),
        "$promise->then() should have been called."
    );
    assert!(
        !is_set(&failure_callable_called),
        "Failure callable should not be called when request is successful."
    );
}

#[test]
fn testPostRequest() {
    let _guard = set_up();
    let client = HttplugClient::new(native());

    let request = client
        .create_request(b"POST", "http://localhost:8057/post".into())
        .unwrap()
        .with_body(client.create_stream(b"foo=0123456789").unwrap())
        .unwrap();

    let response = client.send_request(&request).unwrap();
    let body = json(&response.get_body().to_php_string().unwrap());

    assert_eq!(
        serde_json::json!({"foo": "0123456789", "REQUEST_METHOD": "POST"}),
        body
    );
}

#[test]
fn testRequestWithEmptyUnknownSizeBodyDoesNotPassAStreamingBody() {
    let seen = Arc::new(Mutex::new(None));
    let recorder = Arc::clone(&seen);
    let client = HttplugClient::new(MockHttpClient::with_factory(ResponseFactory::callback(
        move |method, _url, options| {
            *recorder.lock().unwrap_or_else(PoisonError::into_inner) =
                Some((method.to_owned(), options.get(&Key::from("body")).cloned()));
            Ok(Returned::from(MockResponse::new("", PhpArray::new())))
        },
    )));
    let body = UnknownSizeStream::new("", false);
    body.get_contents().unwrap();

    client
        .send_request(
            &client
                .create_request(b"TRACE", "http://localhost".into())
                .unwrap()
                .with_body(body)
                .unwrap(),
        )
        .unwrap();

    let (method, sent) = seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap();
    assert_eq!("TRACE", method);
    assert_eq!(Some(Value::from("")), sent);
}

#[test]
fn testNetworkException() {
    let _guard = set_up();
    let _port = port_8058();
    let client = HttplugClient::new(native());

    let result = client.send_request(
        &client
            .create_request(b"GET", "http://localhost:8058".into())
            .unwrap(),
    );
    assert!(matches!(result, Err(HttplugException::Network(_))));
}

#[test]
fn testAsyncNetworkException() {
    let _guard = set_up();
    let _port = port_8058();
    let client = HttplugClient::new(native());

    let promise = client
        .send_async_request(
            &client
                .create_request(b"GET", "http://localhost:8058".into())
                .unwrap(),
        )
        .unwrap();
    let success_callable_called = flag();
    let failure_callable_called = flag();
    promise
        .then(
            Some(on_success(&success_callable_called)),
            Some(on_failure(&failure_callable_called)),
        )
        .unwrap();

    promise.wait(false).unwrap();
    assert!(
        !is_set(&success_callable_called),
        "Success callable should not be called when request fails."
    );
    assert!(
        is_set(&failure_callable_called),
        "Failure callable was never called."
    );
    assert_eq!(REJECTED, promise.get_state().as_str());

    let e = promise.wait(true).unwrap_err();
    assert!(NetworkException::from_value(&e).is_some());
}

#[test]
fn testRequestException() {
    let _guard = set_up();
    let client = HttplugClient::new(native());

    let result = client.send_request(
        &client
            .create_request(b"BAD.METHOD", "http://localhost:8057".into())
            .unwrap(),
    );
    assert!(matches!(result, Err(HttplugException::Request(_))));
}

#[test]
fn testRetry404() {
    let _guard = set_up();
    let client = Arc::new(HttplugClient::new(native()));

    let success_callable_called = flag();
    let failure_callable_called = flag();

    let on_fulfilled = {
        let called = Arc::clone(&success_callable_called);
        let client = Arc::clone(&client);
        callback(move |value| {
            assert_eq!(404, response(&value).get_status_code());
            set(&called);

            Ok(client
                .send_async_request(
                    &client
                        .create_request(b"GET", "http://localhost:8057".into())
                        .unwrap(),
                )?
                .to_value())
        })
    };
    let promise = client
        .send_async_request(
            &client
                .create_request(b"GET", "http://localhost:8057/404".into())
                .unwrap(),
        )
        .unwrap()
        .then(
            Some(on_fulfilled),
            Some(on_failure(&failure_callable_called)),
        )
        .unwrap();

    let value = promise.wait(true).unwrap();

    assert!(is_set(&success_callable_called));
    assert!(!is_set(&failure_callable_called));
    assert_eq!(200, response(&value).get_status_code());
}

#[test]
fn testRetryNetworkError() {
    let _guard = set_up();
    let client = Arc::new(HttplugClient::new(native()));

    let success_callable_called = flag();
    let failure_callable_called = flag();

    let on_rejected = {
        let called = Arc::clone(&failure_callable_called);
        let client = Arc::clone(&client);
        callback(move |exception| {
            assert!(NetworkException::from_value(&exception).is_some());
            let previous = NetworkException::from_value(&exception)
                .and_then(|e| php_http_httplug::exception::Exception::previous(e).cloned())
                .unwrap();
            assert_eq!(
                "Symfony\\Component\\HttpClient\\Exception\\TransportException",
                Exception::from_value(&previous).unwrap().class()
            );
            set(&called);

            Ok(client
                .send_async_request(
                    &client
                        .create_request(b"GET", "http://localhost:8057".into())
                        .unwrap(),
                )?
                .to_value())
        })
    };
    let promise = client
        .send_async_request(
            &client
                .create_request(b"GET", "http://localhost:8057/chunked-broken".into())
                .unwrap(),
        )
        .unwrap()
        .then(
            Some(on_success(&success_callable_called)),
            Some(on_rejected),
        )
        .unwrap();

    let value = promise.wait(true).unwrap();

    assert!(!is_set(&success_callable_called));
    assert!(is_set(&failure_callable_called));
    assert_eq!(200, response(&value).get_status_code());
}

#[test]
fn testRetryEarlierError() {
    let is_first_request = Arc::new(AtomicBool::new(true));
    let error_message = "Error occurred before making the actual request.";

    let client = Arc::new(HttplugClient::new(MockHttpClient::with_factory(
        ResponseFactory::callback(move |_method, _url, _options| {
            if is_first_request.swap(false, Ordering::SeqCst) {
                return Err(Exception::transport(error_message));
            }

            Ok(Returned::from(MockResponse::new(
                "OK",
                php_array!["http_code" => 200],
            )))
        }),
    )));

    let request = client.create_request(b"GET", "http://test".into()).unwrap();

    let success_callable_called = flag();
    let failure_callable_called = flag();

    let on_rejected = {
        let called = Arc::clone(&failure_callable_called);
        let client = Arc::clone(&client);
        let request = request.clone();
        callback(move |exception| {
            let e = NetworkException::from_value(&exception).unwrap();
            assert_eq!(
                error_message.as_bytes(),
                php_http_httplug::exception::Exception::message(e).as_bytes()
            );
            set(&called);

            // Ensure arbitrary levels of promises work.
            let client = Arc::clone(&client);
            let request = request.clone();
            Ok(FulfilledPromise::new(Value::Null)
                .then(
                    Some(callback(move |_| {
                        let client = Arc::clone(&client);
                        let request = request.clone();
                        Ok(GuzzleFulfilledPromise::new(Value::Null)?
                            .then(
                                Some(guzzle_callback(move |_| {
                                    Ok(client.send_async_request(&request)?.to_value())
                                })),
                                None,
                            )
                            .to_value())
                    })),
                    None,
                )?
                .to_value())
        })
    };
    let promise = client
        .send_async_request(&request)
        .unwrap()
        .then(
            Some(on_success(&success_callable_called)),
            Some(on_rejected),
        )
        .unwrap();

    let value = promise.wait(true).unwrap();

    assert!(!is_set(&success_callable_called));
    assert!(is_set(&failure_callable_called));
    let response = response(&value);
    assert_eq!(200, response.get_status_code());
    assert_eq!(
        b"OK".as_slice(),
        response.get_body().to_php_string().unwrap().as_bytes()
    );
}

#[test]
fn testInvalidHeaderResponse() {
    let response_headers = php_array![
        // space in header name not allowed in RFC 7230
        " X-XSS-Protection" => "0",
        "Cache-Control" => "no-cache",
    ];
    let response = MockResponse::new(
        "body",
        php_array!["response_headers" => Value::Array(response_headers)],
    );
    assert!(
        php2rs_rustfony_http_client::ResponseInterface::get_headers(&*response, true)
            .unwrap()
            .contains_key(&Key::from(" x-xss-protection"))
    );

    let client = HttplugClient::new(MockHttpClient::with_factory(ResponseFactory::response(
        response,
    )));
    let request = client
        .create_request(b"POST", "http://localhost:8057/post".into())
        .unwrap()
        .with_body(client.create_stream(b"foo=0123456789").unwrap())
        .unwrap();

    let result_response = client.send_request(&request).unwrap();
    assert_eq!(1, result_response.get_headers().len());
}

#[test]
fn testResponseReasonPhrase() {
    let response_headers = php_array!["HTTP/1.1 103 Very Early Hints"];
    let response = MockResponse::new(
        "body",
        php_array!["response_headers" => Value::Array(response_headers)],
    );

    let client = HttplugClient::new(MockHttpClient::with_factory(ResponseFactory::response(
        response,
    )));
    let request = client
        .create_request(b"POST", "http://localhost:8057/post".into())
        .unwrap()
        .with_body(client.create_stream(b"foo=0123456789").unwrap())
        .unwrap();

    let result_response = client.send_request(&request).unwrap();
    assert_eq!(
        b"Very Early Hints".as_slice(),
        result_response.get_reason_phrase().as_bytes()
    );
}

#[test]
fn testAutoUpgradeHttpVersion() {
    let client_without_option = HttplugClient::new(MockHttpClient::with_factory(
        ResponseFactory::callback(|_method, _url, options| {
            // `'HTTP/'.$options['http_version'] ?? ''`: the concatenation
            // binds first, so a null version gives 'HTTP/'.
            let version = options
                .get(&Key::from("http_version"))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            let body = serde_json::json!({
                "SERVER_PROTOCOL": format!("HTTP/{}", String::from_utf8_lossy(version.as_bytes())),
            });
            Ok(Returned::from(MockResponse::new(
                body.to_string().as_str(),
                php_array![
                    "response_headers" => Value::Array(php_array![
                        "Content-Type" => "application/json",
                    ]),
                ],
            )))
        }),
    ));
    let client_with_option_false = client_without_option
        .with_options(php_array!["auto_upgrade_http_version" => false])
        .unwrap();

    for http_version in ["1.0", "1.1", "2.0", "3.0"] {
        let request = client_without_option
            .create_request(b"GET", "http://localhost:8057".into())
            .unwrap()
            .with_protocol_version(http_version.as_bytes())
            .unwrap();

        let response_without_option = client_without_option.send_request(&request).unwrap();
        let body_without_option =
            json(&response_without_option.get_body().to_php_string().unwrap());
        if http_version == "1.0" {
            assert_eq!("HTTP/1.0", body_without_option["SERVER_PROTOCOL"]);
        } else {
            assert_eq!("HTTP/", body_without_option["SERVER_PROTOCOL"]);
        }

        let response_with_option_false = client_with_option_false.send_request(&request).unwrap();
        let body_with_option_false = json(
            &response_with_option_false
                .get_body()
                .to_php_string()
                .unwrap(),
        );
        assert_eq!(
            format!("HTTP/{http_version}"),
            body_with_option_false["SERVER_PROTOCOL"]
        );
    }
}

/// An expander that gives the URL back and logs it in `$urls`.
fn logging_expander() -> (Log<String>, Expander) {
    let urls = Log::default();
    let log = Arc::clone(&urls);
    let expander: Expander = Arc::new(move |url: &[u8], _: &PhpArray| {
        log.lock()
            .unwrap()
            .push(String::from_utf8_lossy(url).into_owned());
        Ok(url.to_vec())
    });
    (urls, expander)
}

/// 1001 response headers.
fn too_many_headers() -> Arc<MockResponse> {
    let headers = (0..=1000).map(|i| Value::from(format!("X-Foo-{i}: bar")));
    MockResponse::new(
        "body",
        php_array!["response_headers" => PhpArray::list(headers)],
    )
}

#[test]
fn testUrisAreNotUriTemplates() {
    let (urls, expander) = logging_expander();
    let client = HttplugClient::new(UriTemplateHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        Some(expander),
        php_array!["secret" => "secret-token"],
    ));
    let request = client
        .create_request(b"GET", "http://{secret}@example.com/".into())
        .unwrap();

    client.send_request(&request).unwrap();
    client
        .send_async_request(&request)
        .unwrap()
        .wait(true)
        .unwrap();

    assert_eq!(
        vec!["http://%7Bsecret%7D@example.com/"; 2],
        *urls.lock().unwrap()
    );
}

#[rstest]
#[case::longer((1 << 21) + 1, "Uploaded stream is longer than expected.")]
#[case::shorter((1 << 21) - 1, "Uploaded stream is shorter than expected.")]
fn testRequestBodyNotMatchingItsSize(#[case] length: usize, #[case] expected_message: &str) {
    let client = HttplugClient::new(MockHttpClient::with_factory(ResponseFactory::None));
    let request = client
        .create_request(b"POST", "http://localhost".into())
        .unwrap()
        .with_body(UnknownSizeStream::truncated(1 << 21, length))
        .unwrap();

    let e = client.send_request(&request).err().unwrap();
    assert!(matches!(e, HttplugException::Network(_)));
    assert_eq!(
        format!("Http\\Client\\Exception\\NetworkException: {expected_message}"),
        e.to_string()
    );
}

#[test]
fn testAsyncTooManyResponseHeaders() {
    let client = HttplugClient::new(MockHttpClient::with_factory(ResponseFactory::response(
        too_many_headers(),
    )));
    let request = client
        .create_request(b"GET", "http://localhost:8057".into())
        .unwrap();
    let promise = client.send_async_request(&request).unwrap();
    client.wait(None, None).unwrap();

    assert_eq!(REJECTED, promise.get_state().as_str());

    let e = promise.wait(true).unwrap_err();
    let e = NetworkException::from_value(&e).unwrap();
    assert_eq!(
        "Http\\Client\\Exception\\NetworkException: The response has more than 1000 headers.",
        e.to_string()
    );
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    forwards_the_shutdown_flag(|inner| {
        let client = HttplugClient::new(inner);
        move |shutdown| {
            if shutdown {
                client.shutdown();
            } else {
                client.reset();
            }
        }
    });
}

#[rstest]
#[case::unknown_size(None)]
#[case::known_size(Some(7))]
fn testConsumedBodyWithFailedRewind(#[case] size: Option<i64>) {
    let body = UnknownSizeStream::with_failing_seek("payload", size);
    body.get_contents().unwrap();
    let client = HttplugClient::new(MockHttpClient::with_factory(ResponseFactory::None));
    let request = client
        .create_request(b"POST", "https://example.com".into())
        .unwrap()
        .with_body(body)
        .unwrap();

    let Err(HttplugException::Network(e)) = client.send_request(&request) else {
        panic!("a NetworkException");
    };
    assert!(
        e.to_string().contains("Cannot rewind the request body."),
        "{e}"
    );
}

//! The tests of Psr18ClientTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f.
//!
//! `new Psr18Client($client, $factory, $factory)` is
//! [`Psr18Client::with_factories`] and `new Psr18Client($client)` is
//! [`Psr18Client::new`]; the factory is Nyholm's [`Psr17Factory`].
//! `expectException(Psr18NetworkException::class)` matches the
//! [`Psr18Exception`] variant. The fixture `UnknownSizeStream` is
//! [`UnknownSizeStream`](crate::unknown_size_stream::UnknownSizeStream) here. The `ob_gzhandler()` function that
//! `testSendRequest` requires is there (the test server compresses).
//!
//! Upstream: symfony/http-client Tests/Psr18ClientTest.php

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_client::http_client_trait::{BodyCallback, CHUNK_SIZE};
use php2rs_rustfony_http_client::uri_template_http_client::Expander;
use php2rs_rustfony_http_client::{
    CurlHttpClient, MockHttpClient, MockResponse, NativeHttpClient, Psr18Client, Psr18Exception,
    ResponseFactory, Returned, TraceableHttpClient, UriTemplateHttpClient,
};
use psr_http_client::ClientInterface;
use psr_http_factory::{RequestFactoryInterface, StreamFactoryInterface};
use psr_http_message::{MessageInterface, ResponseInterface as _, StreamInterface};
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

fn option<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    options.get(&Key::from(key))
}

#[test]
fn testSendRequest() {
    let _guard = set_up();
    let factory = Psr17Factory;
    let client = Psr18Client::with_factories(native(), factory, factory);

    let response = client
        .send_request(
            &factory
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
fn testPostRequest() {
    let _guard = set_up();
    let factory = Psr17Factory;
    let client = Psr18Client::with_factories(native(), factory, factory);

    let request = factory
        .create_request(b"POST", "http://localhost:8057/post".into())
        .unwrap()
        .with_body(factory.create_stream(b"foo=0123456789").unwrap())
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
    let factory = Psr17Factory;
    let body = UnknownSizeStream::new("", false);
    body.get_contents().unwrap();
    let seen = Arc::new(Mutex::new(None));
    let recorder = Arc::clone(&seen);
    let client = Psr18Client::with_factories(
        MockHttpClient::with_factory(ResponseFactory::callback(move |method, _url, options| {
            *recorder.lock().unwrap_or_else(PoisonError::into_inner) =
                Some((method.to_owned(), option(options, "body").cloned()));
            Ok(Returned::from(MockResponse::new("", PhpArray::new())))
        })),
        factory,
        factory,
    );

    client
        .send_request(
            &factory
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
fn testRequestWithConsumedSeekableUnknownSizeBodyIsRestreamed() {
    let factory = Psr17Factory;
    let body = UnknownSizeStream::new("IMPORTANT-PAYLOAD", true);
    body.get_contents().unwrap();
    assert!(body.eof());
    let sent_body = Arc::new(Mutex::new(None));
    let recorder = Arc::clone(&sent_body);
    let client = Psr18Client::with_factories(
        MockHttpClient::with_factory(ResponseFactory::callback(move |_method, _url, options| {
            let sent = option(options, "body").cloned().unwrap_or(Value::Null);
            let sent = if let Value::String(sent) = sent {
                sent.as_bytes().to_vec()
            } else {
                // `$sentBody()` until it gives ''.
                let callback = sent
                    .as_object()
                    .unwrap()
                    .downcast_ref::<BodyCallback>()
                    .unwrap();
                let mut received = Vec::new();
                loop {
                    let chunk = callback.read(CHUNK_SIZE)?;
                    if chunk.is_empty() {
                        break;
                    }
                    received.extend(chunk);
                }
                received
            };
            *recorder.lock().unwrap_or_else(PoisonError::into_inner) = Some(sent);
            Ok(Returned::from(MockResponse::new("", PhpArray::new())))
        })),
        factory,
        factory,
    );

    client
        .send_request(
            &factory
                .create_request(b"POST", "http://localhost".into())
                .unwrap()
                .with_body(body)
                .unwrap(),
        )
        .unwrap();

    assert_eq!(
        Some(b"IMPORTANT-PAYLOAD".to_vec()),
        sent_body
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    );
}

#[test]
fn testNetworkException() {
    let _guard = set_up();
    let _port = port_8058();
    let factory = Psr17Factory;
    let client = Psr18Client::with_factories(native(), factory, factory);

    let result = client.send_request(
        &factory
            .create_request(b"GET", "http://localhost:8058".into())
            .unwrap(),
    );
    assert!(matches!(result, Err(Psr18Exception::Network(_))));
}

#[test]
fn testRequestException() {
    let _guard = set_up();
    let factory = Psr17Factory;
    let client = Psr18Client::with_factories(native(), factory, factory);

    let result = client.send_request(
        &factory
            .create_request(b"BAD.METHOD", "http://localhost:8057".into())
            .unwrap(),
    );
    assert!(matches!(result, Err(Psr18Exception::Request(_))));
}

#[test]
fn test404() {
    let _guard = set_up();
    let factory = Psr17Factory;
    let client = Psr18Client::new(native());

    let response = client
        .send_request(
            &factory
                .create_request(b"GET", "http://localhost:8057/404".into())
                .unwrap(),
        )
        .unwrap();
    assert_eq!(404, response.get_status_code());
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

    let client = Psr18Client::new(MockHttpClient::with_factory(ResponseFactory::response(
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

    let client = Psr18Client::new(MockHttpClient::with_factory(ResponseFactory::response(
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
    let client_without_option = Psr18Client::new(MockHttpClient::with_factory(
        ResponseFactory::callback(|_method, _url, options| {
            // `'HTTP/'.$options['http_version'] ?? ''`: the concatenation
            // binds first, so a null version gives 'HTTP/'.
            let version = option(options, "http_version")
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

#[test]
fn testSendRequestWithTraceableClient() {
    let _guard = set_up();
    let factory = Psr17Factory;
    let client = TraceableHttpClient::new(CurlHttpClient::default_client(), None, None);
    let client = Psr18Client::with_factories(client, factory, factory);

    let response = client.send_request(&get("http://localhost:8057")).unwrap();

    assert_eq!(200, response.get_status_code());
    let body = json(&response.get_body().to_php_string().unwrap());
    assert_eq!("HTTP/1.1", body["SERVER_PROTOCOL"]);
}

/// `$factory->createRequest('GET', $url)`.
fn get(url: &str) -> nyholm_psr7::Request {
    Psr17Factory.create_request(b"GET", url.into()).unwrap()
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
    let factory = Psr17Factory;
    let client = UriTemplateHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        Some(expander),
        php_array!["secret" => "secret-token"],
    );
    let client = Psr18Client::with_factories(client, factory, factory);

    client
        .send_request(&get("http://{secret}@example.com/"))
        .unwrap();

    assert_eq!(
        vec!["http://%7Bsecret%7D@example.com/"],
        *urls.lock().unwrap()
    );
}

#[rstest]
#[case::longer((1 << 21) + 1, "Uploaded stream is longer than expected.")]
#[case::shorter((1 << 21) - 1, "Uploaded stream is shorter than expected.")]
fn testRequestBodyNotMatchingItsSize(#[case] length: usize, #[case] expected_message: &str) {
    let factory = Psr17Factory;
    let client = MockHttpClient::with_factory(ResponseFactory::None);
    let client = Psr18Client::with_factories(client, factory, factory);
    let request = factory
        .create_request(b"POST", "http://localhost".into())
        .unwrap()
        .with_body(UnknownSizeStream::truncated(1 << 21, length))
        .unwrap();

    let e = client.send_request(&request).err().unwrap();
    assert!(matches!(e, Psr18Exception::Network(_)));
    assert_eq!(
        format!("Symfony\\Component\\HttpClient\\Psr18NetworkException: {expected_message}"),
        e.to_string()
    );
}

#[test]
fn testInvalidHeaderValueResponse() {
    let headers = php_array!["X-Foo" => php_array!["a", "b\x7F", "c"]];
    let response = MockResponse::new("body", php_array!["response_headers" => headers]);

    let client = Psr18Client::new(MockHttpClient::with_factory(ResponseFactory::response(
        response,
    )));
    let result_response = client.send_request(&get("http://localhost:8057")).unwrap();

    let values: Vec<String> = result_response
        .get_header(b"X-Foo")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(vec!["a", "c"], values);
}

#[test]
fn testResponseHeadersConversionTimeGrowsLinearly() {
    let time = |count: usize| {
        let client = Psr18Client::new(MockHttpClient::with_factory(ResponseFactory::callback(
            move |_, _, _| {
                let values = PhpArray::list(vec![Value::from("bar"); count]);
                let headers = php_array!["X-Foo" => values];
                let info = php_array!["response_headers" => headers];
                Ok(Returned::from(MockResponse::new("body", info)))
            },
        )));
        let request = get("http://localhost:8057");

        (0..3)
            .map(|_| {
                let start = Instant::now();
                client.send_request(&request).unwrap();
                start.elapsed()
            })
            .min()
            .unwrap()
    };

    // 16 times more values: linear conversion takes about 16 times longer, quadratic conversion 256 times longer
    assert!(time(20000) < 64 * time(1250));
}

#[test]
fn testTooManyResponseHeaders() {
    let client = Psr18Client::new(MockHttpClient::with_factory(ResponseFactory::response(
        too_many_headers(),
    )));

    let e = client
        .send_request(&get("http://localhost:8057"))
        .err()
        .unwrap();
    assert!(matches!(e, Psr18Exception::Network(_)));
    assert_eq!(
        "Symfony\\Component\\HttpClient\\Psr18NetworkException: The response has more than 1000 headers.",
        e.to_string()
    );
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    forwards_the_shutdown_flag(|inner| {
        let client = Psr18Client::new(inner);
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
    let factory = Psr17Factory;
    let body = UnknownSizeStream::with_failing_seek("payload", size);
    body.get_contents().unwrap();
    let client = MockHttpClient::with_factory(ResponseFactory::None);
    let client = Psr18Client::with_factories(client, factory, factory);
    let request = factory
        .create_request(b"POST", "https://example.com".into())
        .unwrap()
        .with_body(body)
        .unwrap();

    let e = client.send_request(&request).err().unwrap();
    assert!(matches!(e, Psr18Exception::Network(_)));
    assert_eq!(
        "Symfony\\Component\\HttpClient\\Psr18NetworkException: Cannot rewind the request body.",
        e.to_string()
    );
}

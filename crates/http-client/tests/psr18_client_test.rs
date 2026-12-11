//! The tests of Psr18ClientTest.php at symfony/http-client
//! f892301df77ac25613b19fc2450139c950d1368a.
//!
//! `new Psr18Client($client, $factory, $factory)` is
//! [`Psr18Client::with_factories`] and `new Psr18Client($client)` is
//! [`Psr18Client::new`]; the factory is Nyholm's [`Psr17Factory`].
//! `expectException(Psr18NetworkException::class)` matches the
//! [`Psr18Exception`] variant. The fixture `UnknownSizeStream` is
//! [`UnknownSizeStream`] here. The `ob_gzhandler()` function that
//! `testSendRequest` requires is there (the test server compresses).
//!
//! Upstream: symfony/http-client Tests/Psr18ClientTest.php Tests/Fixtures/UnknownSizeStream.php

use std::sync::{Arc, Mutex, PoisonError};

use nyholm_psr7::{Psr17Factory, Stream};
use php_value::stream::Resource;
use php_value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use psr_http_client::ClientInterface;
use psr_http_factory::{RequestFactoryInterface, StreamFactoryInterface};
use psr_http_message::{
    MessageInterface, ResponseInterface as _, Stream as PsrStream, StreamInterface, Whence,
};
use symfony_http_client::http_client_trait::{BodyCallback, CHUNK_SIZE};
use symfony_http_client::{
    MockHttpClient, MockResponse, NativeHttpClient, Psr18Client, Psr18Exception, ResponseFactory,
    Returned,
};

use crate::http_client_test_case::{port_8058, set_up};

fn native() -> NativeHttpClient {
    NativeHttpClient::new(PhpArray::new(), 6).unwrap()
}

fn json(body: &PhpString) -> serde_json::Value {
    serde_json::from_slice(body.as_bytes()).unwrap()
}

/// `Tests\Fixtures\UnknownSizeStream`: a stream whose size is unknown,
/// seekable or not, over a Nyholm stream.
struct UnknownSizeStream {
    inner: PsrStream,
    seekable: bool,
}

impl UnknownSizeStream {
    fn new(content: &str, seekable: bool) -> Arc<Self> {
        Arc::new(Self {
            inner: Stream::create(content),
            seekable,
        })
    }
}

impl StreamInterface for UnknownSizeStream {
    fn to_php_string(&self) -> PhpString {
        self.inner.to_php_string()
    }

    fn close(&self) {
        self.inner.close();
    }

    fn detach(&self) -> Option<Resource> {
        self.inner.detach()
    }

    fn get_size(&self) -> Option<i64> {
        None
    }

    fn tell(&self) -> Result<i64, Thrown> {
        self.inner.tell()
    }

    fn eof(&self) -> bool {
        self.inner.eof()
    }

    fn is_seekable(&self) -> bool {
        self.seekable
    }

    fn seek(&self, offset: i64, whence: Whence) -> Result<(), Thrown> {
        if !self.seekable {
            return Err(Thrown::new(
                "RuntimeException",
                "Stream is not seekable.",
                0,
            ));
        }
        self.inner.seek(offset, whence)
    }

    fn rewind(&self) -> Result<(), Thrown> {
        self.seek(0, Whence::Set)
    }

    fn is_writable(&self) -> bool {
        false
    }

    fn write(&self, _string: &[u8]) -> Result<i64, Thrown> {
        Err(Thrown::new(
            "RuntimeException",
            "Stream is not writable.",
            0,
        ))
    }

    fn is_readable(&self) -> bool {
        true
    }

    fn read(&self, length: i64) -> Result<PhpString, Thrown> {
        self.inner.read(length)
    }

    fn get_contents(&self) -> Result<PhpString, Thrown> {
        self.inner.get_contents()
    }

    fn get_metadata(&self, key: Option<&[u8]>) -> Value {
        self.inner.get_metadata(key)
    }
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

    let body = json(&response.get_body().to_php_string());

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
        .with_body(factory.create_stream(b"foo=0123456789"))
        .unwrap();

    let response = client.send_request(&request).unwrap();
    let body = json(&response.get_body().to_php_string());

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
        symfony_http_client::ResponseInterface::get_headers(&*response, true)
            .unwrap()
            .contains_key(&Key::from(" x-xss-protection"))
    );

    let client = Psr18Client::new(MockHttpClient::with_factory(ResponseFactory::response(
        response,
    )));
    let request = client
        .create_request(b"POST", "http://localhost:8057/post".into())
        .unwrap()
        .with_body(client.create_stream(b"foo=0123456789"))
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
        .with_body(client.create_stream(b"foo=0123456789"))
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
            .try_with_protocol_version(http_version.as_bytes())
            .unwrap();

        let response_without_option = client_without_option.send_request(&request).unwrap();
        let body_without_option = json(&response_without_option.get_body().to_php_string());
        if http_version == "1.0" {
            assert_eq!("HTTP/1.0", body_without_option["SERVER_PROTOCOL"]);
        } else {
            assert_eq!("HTTP/", body_without_option["SERVER_PROTOCOL"]);
        }

        let response_with_option_false = client_with_option_false.send_request(&request).unwrap();
        let body_with_option_false = json(&response_with_option_false.get_body().to_php_string());
        assert_eq!(
            format!("HTTP/{http_version}"),
            body_with_option_false["SERVER_PROTOCOL"]
        );
    }
}

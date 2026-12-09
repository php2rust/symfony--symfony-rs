//! Port of Symfony\Component\HttpClient\Tests\Response\TransportResponseTraitTest.php.
//!
//! The server's router is upstream's Fixtures/inflate/index.php. The
//! `native` case runs here; `curl` comes with `CurlHttpClient`, and `amp`
//! is n/a as for the other Amp tests.
//!
//! Upstream: symfony/http-client Tests/Response/TransportResponseTraitTest.php Tests/Fixtures/inflate/index.php

use std::io::{self, Write};
use std::sync::{Mutex, OnceLock, PoisonError};

use flate2::Compression;
use flate2::write::GzEncoder;
use php_value::PhpArray;
use symfony_http_client::{HttpClientInterface, NativeHttpClient, ResponseInterface};
use symfony_http_client_contracts::test::{Output, Process, Request, TestHttpServer};

const PORT: i32 = 8097;

/// `json_encode(array_fill(0, 1500, array_fill(0, 1500, 0)))`.
fn matrix() -> Vec<u8> {
    let row = format!("[{}]", vec!["0"; 1500].join(","));
    format!("[{}]", vec![row.as_str(); 1500].join(",")).into_bytes()
}

/// `Fixtures/inflate/index.php`.
fn inflate(request: &Request, output: &mut Output<'_>) -> io::Result<()> {
    let target = request.target();
    let path = target.split(|&b| b == b'?').next().unwrap_or_default();
    match path {
        b"/matrix-error" => output.http_response_code(500),
        b"/matrix" => {}
        _ => return Ok(()),
    }
    // 4 MB of JSON, which gzip shrinks by about 600 times
    let body = matrix();

    output.header(b"Content-Type: application/json", true, 0);
    output.header(b"Content-Encoding: gzip", true, 0);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&body)?;
    output.echo(&encoder.finish()?)
}

/// `setUpBeforeClass()`: the server, started once.
fn set_up() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    static SERVER: OnceLock<Process> = OnceLock::new();
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    SERVER.get_or_init(|| TestHttpServer::start_with(PORT, inflate).expect("the inflate server"));
    guard
}

fn create_client() -> NativeHttpClient {
    NativeHttpClient::new(PhpArray::new(), 6).expect("the client")
}

fn url(path: &str) -> String {
    format!("http://localhost:{PORT}{path}")
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testHighlyCompressedBodyIsAccepted() {
    let _guard = set_up();
    let response = create_client()
        .request("GET", url("/matrix").as_bytes(), PhpArray::new())
        .unwrap();

    assert!(matrix() == response.get_content(true).unwrap().as_bytes());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testHighlyCompressedErrorBodyStaysReadableWhenTheResponseIsDiscarded() {
    let _guard = set_up();
    let client = create_client();
    let url = url("/matrix-error");

    // The response is discarded: PHP throws from its destructor.
    let e = client
        .request("GET", url.as_bytes(), PhpArray::new())
        .and_then(ResponseInterface::destruct)
        .expect_err("Symfony\\Component\\HttpClient\\Exception\\ServerException expected");
    assert!(
        e.is_a("Symfony\\Component\\HttpClient\\Exception\\ServerException"),
        "{e:?}"
    );
    assert_eq!(
        format!("HTTP/1.1 500 Internal Server Error returned for \"{url}\".").as_bytes(),
        e.message().as_bytes()
    );

    let response = e.response().expect("the response");
    assert!(matrix() == response.get_content(false).unwrap().as_bytes());
}

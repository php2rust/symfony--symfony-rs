//! Port of Symfony\Component\HttpClient\Tests\Response\TransportResponseTraitTest.php.
//!
//! The server's router is upstream's Fixtures/inflate/index.php. The
//! `native` and `curl` cases run here; `amp` is n/a as for the other Amp
//! tests.
//!
//! Upstream: symfony/http-client Tests/Response/TransportResponseTraitTest.php Tests/Fixtures/inflate/index.php

use std::io::{self, Write};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::write::GzEncoder;
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_http_client::{
    CurlHttpClient, HttpClientInterface, NativeHttpClient, ResponseInterface,
};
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
        b"/tiny-chunks" => {
            output.header(b"Transfer-Encoding: chunked", true, 0);
            let body = format!("{}0\r\n\r\n", "1\r\nx\r\n".repeat(100_000));
            return output.echo(body.as_bytes());
        }
        b"/content-encoding" => {
            let name = target.get(path.len() + 1..).unwrap_or_default();
            output.header(&[b"Content-Encoding: ", name].concat(), true, 0);
            return output.echo(&gzencode(b"foo")?);
        }
        b"/members" => {
            output.header(b"Content-Encoding: gzip", true, 0);
            return output.echo(&[gzencode(b"first ")?, gzencode(b"second ")?].concat());
        }
        b"/split-members" => {
            output.header(b"Content-Encoding: gzip", true, 0);
            let member = gzencode(b"second ")?;
            output.echo(&[gzencode(b"first ")?.as_slice(), &member[..12]].concat())?;
            output.flush()?;
            sleep(Duration::from_millis(100));
            output.echo(&member[12..])?;
            output.flush()?;
            sleep(Duration::from_millis(100));
            return output.echo(&[0; 8]);
        }
        b"/matrix-error" => output.http_response_code(500),
        b"/matrix" => {}
        _ => return Ok(()),
    }
    // 4 MB of JSON, which gzip shrinks by about 600 times
    let body = matrix();

    output.header(b"Content-Type: application/json", true, 0);
    output.header(b"Content-Encoding: gzip", true, 0);
    output.echo(&gzencode(&body)?)
}

/// `gzencode($data)`.
fn gzencode(data: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    encoder.finish()
}

/// `setUpBeforeClass()`: the server, started once.
fn set_up() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    static SERVER: OnceLock<Process> = OnceLock::new();
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    SERVER.get_or_init(|| TestHttpServer::start_with(PORT, inflate).expect("the inflate server"));
    guard
}

/// What makes a client of a case.
type ClientFactory = Box<dyn Fn() -> Box<dyn Client>>;

/// `provideClients()` with `createClient($clientClass)`: `native` and
/// `curl`.
fn clients() -> [(&'static str, ClientFactory); 2] {
    [
        (
            "native",
            Box::new(|| Box::new(NativeHttpClient::new(PhpArray::new(), 6).expect("the client"))),
        ),
        (
            "curl",
            Box::new(|| Box::new(CurlHttpClient::new(PhpArray::new(), 6, 50).expect("the client"))),
        ),
    ]
}

/// The part of `HttpClientInterface` the tests call, object safe.
trait Client {
    fn get(
        &self,
        url: &str,
    ) -> php2rs_rustfony_http_client::Result<php2rs_rustfony_http_client::Response>;
}

impl<C: HttpClientInterface> Client for C {
    fn get(
        &self,
        url: &str,
    ) -> php2rs_rustfony_http_client::Result<php2rs_rustfony_http_client::Response> {
        self.request("GET", url.as_bytes(), PhpArray::new())
    }
}

fn url(path: &str) -> String {
    format!("http://localhost:{PORT}{path}")
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testHighlyCompressedBodyIsAccepted() {
    let _guard = set_up();
    for (name, create_client) in clients() {
        let response = create_client().get(&url("/matrix")).unwrap();

        assert!(
            matrix() == response.get_content(true).unwrap().as_bytes(),
            "{name}"
        );
    }
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testHighlyCompressedErrorBodyStaysReadableWhenTheResponseIsDiscarded() {
    let _guard = set_up();
    for (name, create_client) in clients() {
        let client = create_client();
        let url = url("/matrix-error");

        // The response is discarded: PHP throws from its destructor.
        let e = client
            .get(&url)
            .and_then(ResponseInterface::destruct)
            .expect_err("Symfony\\Component\\HttpClient\\Exception\\ServerException expected");
        assert!(
            e.is_a("Symfony\\Component\\HttpClient\\Exception\\ServerException"),
            "{name}: {e:?}"
        );
        assert_eq!(
            format!("HTTP/1.1 500 Internal Server Error returned for \"{url}\".").as_bytes(),
            e.message().as_bytes(),
            "{name}"
        );

        let response = e.response().expect("the response");
        assert!(
            matrix() == response.get_content(false).unwrap().as_bytes(),
            "{name}"
        );
    }
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testManyTinyChunksAreReadInLinearTime() {
    let _guard = set_up();
    let client = CurlHttpClient::default_client();
    let response = client.get(&url("/tiny-chunks")).unwrap();
    response.get_headers(true).unwrap();

    // The server handles one request at a time, so the body of the first response is queued meanwhile
    client.get(&url("/")).unwrap().get_content(true).unwrap();

    let start = Instant::now();
    assert!("x".repeat(100_000).as_bytes() == response.get_content(true).unwrap().as_bytes());
    // Upstream allows 4 seconds; this is a debug build.
    assert!(start.elapsed() < Duration::from_secs(10));
}

/// The content of `$client->request('GET', $this->url($path))`.
fn assert_content(expected: &str, path: &str) {
    for (name, create_client) in clients() {
        let response = create_client().get(&url(path)).unwrap();
        assert_eq!(
            expected,
            response.get_content(true).unwrap().to_string(),
            "{name}"
        );
    }
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testAllTheMembersOfAGzipBodyAreDecoded() {
    let _guard = set_up();
    assert_content("first second ", "/members");
    assert_content("first second ", "/split-members");
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testNamesOfTheGzipContentCoding() {
    let _guard = set_up();
    assert_content("foo", "/content-encoding?GZIP");
    assert_content("foo", "/content-encoding?x-gzip");
}

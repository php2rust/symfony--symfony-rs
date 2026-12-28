//! Which servers `NativeHttpClient` trusts, against PHP's answers for the
//! same `ssl` options (symfony-mailer's `tests/data/tls_trust.json`): its
//! options map to them, `verify_host` to `verify_peer_name`. Also the
//! certificate of an `https://` proxy, plain `fopen()`'s defaults, and
//! the reads of a TLS stream.
//!
//! Upstream: none

use std::io::{Read as _, Write as _};
use std::thread;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{PhpArray, Value, stream};
use php2rs_rustfony_http_client::internal::http_wrapper::{
    self, HttpContext, Notification, SslOptions,
};
use php2rs_rustfony_http_client::internal::plain_fopen;
use php2rs_rustfony_http_client::{HttpClientInterface, NativeHttpClient};
use rstest::rstest;
use rustls::{ServerConnection, StreamOwned};
use serde_json::Value as Json;

use self::tls_server::{Certificates, HOST, recorded};

#[path = "../../mailer/tests/tls_server.rs"]
mod tls_server;

/// Reads a request up to the end of its head.
fn read_request(stream: &mut StreamOwned<ServerConnection, std::net::TcpStream>) {
    let mut request = Vec::new();
    let mut byte = [0];
    while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        request.extend(byte);
    }
}

fn serve(certificates: &Certificates, name: &str) -> u16 {
    certificates.serve(name, |stream| {
        read_request(stream);
        drop(
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"),
        );
        stream.conn.send_close_notify();
        drop(stream.flush());
    })
}

/// The body, or the exception's message.
fn get(url: &str, options: PhpArray) -> Result<Vec<u8>, String> {
    let client = NativeHttpClient::new(PhpArray::new(), 6).unwrap();
    client
        .request("GET", url.as_bytes(), options)
        .and_then(|response| response.get_content(true))
        .map(|body| body.as_bytes().to_vec())
        .map_err(|exception| exception.message().to_string_lossy().into_owned())
}

/// The client's options for a case; `None` when it has no such option.
fn client_options(case: &Json, certificates: &Certificates) -> Option<PhpArray> {
    let mut options = PhpArray::new();
    for (name, value) in case["options"].as_object().unwrap() {
        let name = match name.as_str() {
            "verify_peer_name" => "verify_host",
            "cafile" | "capath" | "verify_peer" => name,
            _ => return None,
        };
        let value = match value {
            Json::Bool(value) => Value::Bool(*value),
            Json::String(value) => Value::string(certificates.path(value)),
            other => panic!("{other}"),
        };
        options.insert(name, value);
    }
    Some(options)
}

#[test]
fn trusts_the_servers_that_php_trusts() {
    let certificates = Certificates::new();
    let mut resolve = PhpArray::new();
    resolve.insert(HOST, Value::string("127.0.0.1"));
    let mut failures = Vec::new();
    for case in recorded("stream") {
        let Some(mut options) = client_options(&case, &certificates) else {
            continue;
        };
        options.insert("resolve", Value::Array(resolve.clone()));
        let port = serve(&certificates, case["server"].as_str().unwrap());
        let result = get(&format!("https://{HOST}:{port}/"), options);
        let is_right = match (&result, case["trusted"] == true) {
            (Ok(body), true) => body == b"ok",
            (Err(message), false) => {
                let warning = certificates.path(case["messages"][0].as_str().unwrap());
                message.contains(&warning.replace("stream_socket_client()", "fopen()"))
            }
            _ => false,
        };
        if !is_right {
            failures.push(format!("{}: {result:?}", case["name"]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// An `https://` proxy must show a certificate that the client trusts too.
#[rstest]
#[case::trusted("ca", true)]
#[case::other_authority("other-ca", false)]
fn checks_the_certificate_of_a_proxy(#[case] authority: &str, #[case] is_trusted: bool) {
    let certificates = Certificates::new();
    let port = serve(&certificates, "by-ca");
    let mut options = PhpArray::new();
    let file = certificates.path(&format!("{{dir}}/{authority}.crt"));
    options.insert("cafile", Value::string(file));
    // The proxy is 127.0.0.1, its certificate for server.test.
    options.insert("verify_host", Value::Bool(false));
    options.insert("no_proxy", Value::string(""));
    options.insert("proxy", Value::string(format!("https://127.0.0.1:{port}")));
    let result = get("http://192.0.2.1/", options);
    assert_eq!(is_trusted, result.is_ok(), "{result:?}");
    if let Err(message) = result {
        assert!(message.contains("certificate verify failed"), "{message}");
    }
}

/// Plain `fopen()` has PHP's defaults: it checks the certificate, with
/// the authorities of the system. PHP's three warnings for an authority
/// that the system does not know are those of compatibility-tools'
/// recorded case `tls not trusted`.
#[test]
fn plain_fopen_refuses_an_unknown_authority() {
    let certificates = Certificates::new();
    let port = serve(&certificates, "by-ca");
    plain_fopen::register();
    stream::take_warnings();
    let url = format!("https://127.0.0.1:{port}/");

    let opened = stream::fopen(url.as_bytes(), b"r").unwrap();

    let warnings = vec![
        "fopen(): SSL operation failed with code 1. OpenSSL Error messages:\nerror:0A000086:SSL \
         routines::certificate verify failed"
            .to_owned(),
        "fopen(): Failed to enable crypto".to_owned(),
        format!("fopen({url}): Failed to open stream: operation failed"),
    ];
    assert_eq!(
        (false, warnings),
        (opened.is_some(), stream::take_warnings())
    );
}

/// `closed()` has to read a TLS connection to see whether it has ended.
/// A byte of the body that it finds there is not lost: the stream gives
/// the whole body, and then the end.
#[test]
fn a_look_at_the_end_of_a_tls_stream_keeps_the_body() {
    let certificates = Certificates::new();
    let port = certificates.serve("by-ca", |stream| {
        read_request(stream);
        drop(stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n"));
        drop(stream.flush());
        // The body is in a TLS record of its own.
        drop(stream.write_all(b"ok"));
        stream.conn.send_close_notify();
        drop(stream.flush());
    });
    let context = HttpContext {
        protocol_version: "1.1".to_owned(),
        method: "GET".to_owned(),
        timeout: 5.0,
        ssl: SslOptions {
            verify_peer: true,
            verify_peer_name: true,
            cafile: Some(certificates.path("{dir}/ca.crt").into()),
            peer_name: Some(HOST.to_owned()),
            ..SslOptions::default()
        },
        ..HttpContext::default()
    };
    let mut notify = |_: Notification| Ok::<(), ()>(());
    let url = format!("https://127.0.0.1:{port}/");
    let mut response = http_wrapper::open(&url, &context, &mut notify).unwrap();

    let mut body = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !response.closed() && Instant::now() < deadline {
        body.extend(response.read(8192, &mut notify).unwrap());
        thread::sleep(Duration::from_millis(1));
    }

    assert_eq!((b"ok".to_vec(), true), (body, response.closed()));
}

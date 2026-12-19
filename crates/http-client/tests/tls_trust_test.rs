//! Which servers `NativeHttpClient` trusts, against PHP's answers for the
//! same `ssl` options (symfony-mailer's `tests/data/tls_trust.json`): its
//! options map to them, `verify_host` to `verify_peer_name`.
//!
//! Upstream: none

use std::io::{Read as _, Write as _};

use php_value::{PhpArray, Value};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_http_client::{HttpClientInterface, NativeHttpClient};

use self::tls_server::{Certificates, HOST, recorded};

#[path = "../../mailer/tests/tls_server.rs"]
mod tls_server;

fn serve(certificates: &Certificates, name: &str) -> u16 {
    certificates.serve(name, |stream| {
        let mut request = Vec::new();
        let mut byte = [0];
        while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
            request.extend(byte);
        }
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

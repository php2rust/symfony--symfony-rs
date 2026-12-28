//! Upstream: symfony/mailer Tests/Transport/Smtp/Stream/SocketStreamTest.php
//!
//! `testSocketErrorBeforeConnectError` connects to `smtp.gmail.com:465`
//! upstream, so it needs the internet: PHP reads the `cafile` after the
//! TCP connection (recorded from PHP 8.4.27 against a local listener:
//! ``no valid certs found cafile stream: `…'``). Here the listener is
//! local, so the test runs offline; the assertion is upstream's.

use std::net::TcpListener;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailer::transport::smtp::stream::{SocketStream, Stream};

fn matches(pattern: &str, subject: &str) -> bool {
    Pcre::new(pattern.as_bytes())
        .unwrap()
        .is_match(subject.as_bytes())
        .unwrap()
}

#[test]
fn testSocketErrorNoConnection() {
    let mut s = SocketStream::new().with_port(9999).with_timeout(0.1);
    let error = s.initialize().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        matches("/Connection refused|unable to connect/i", error.message()),
        "{}",
        error.message()
    );
}

#[test]
fn testSocketErrorBeforeConnectError() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = i64::from(listener.local_addr().unwrap().port());
    let mut ssl = PhpArray::new();
    // not a CA file :) (`__FILE__` is absolute in PHP)
    let file = format!(
        "{}/tests/smtp/stream/socket_stream_test.rs",
        env!("CARGO_MANIFEST_DIR")
    );
    ssl.insert("cafile", Value::string(file.as_str()));
    let mut options = PhpArray::new();
    options.insert("ssl", Value::Array(ssl));
    let mut s = SocketStream::new().with_host("127.0.0.1").with_port(port);
    s.set_stream_options(options);
    let error = s.initialize().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        matches(
            r#"/no valid certs found cafile stream|Unable to find the socket transport "ssl"/"#,
            error.message()
        ),
        "{}",
        error.message()
    );
}

/// Not upstream's: for a list that OpenSSL rejects, PHP 8.4.27's
/// `stream_socket_enable_crypto()` is false without a warning, and
/// `stream_socket_client()` warns.
#[test]
fn a_rejected_list_of_ciphers_gives_no_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = i64::from(listener.local_addr().unwrap().port());
    let mut ssl = PhpArray::new();
    ssl.insert("ciphers", Value::string("NONSENSE"));
    let mut options = PhpArray::new();
    options.insert("ssl", Value::Array(ssl));

    let mut s = SocketStream::new().with_host("127.0.0.1").with_port(port);
    s.set_stream_options(options.clone());
    let error = s.initialize().unwrap_err();
    assert_eq!(
        format!(
            "Connection could not be established with host \"ssl://127.0.0.1:{port}\": stream_socket_client(): Failed to enable crypto"
        ),
        error.message()
    );

    let mut s = SocketStream::new()
        .with_host("127.0.0.1")
        .with_port(port)
        .without_tls();
    s.set_stream_options(options);
    s.initialize().unwrap();
    assert!(!s.start_tls().unwrap());
}

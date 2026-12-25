//! Port of TestRedirectServer.php and Fixtures/tls/redirect-server.php: a
//! server on 127.0.0.1:8059 that answers TLS requests with a redirect to
//! the plain URL of the same host and port, and plain requests with their
//! headers as JSON.
//!
//! PHP starts `redirect-server.php` in a process; here it runs on a thread
//! of the test process, with upstream's `Fixtures/tls` certificate (from
//! `upstream/`, see [`crate::php::upstream_fixture`]).
//!
//! Upstream: symfony/http-client Tests/TestRedirectServer.php Tests/Fixtures/tls/redirect-server.php

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, OnceLock};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::php::upstream_fixture;

const PORT: u16 = 8059;

/// `TestRedirectServer::start()`: `false` (with a note on stderr) when the
/// fixture certificate is not there.
pub fn start() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        let Some(config) = tls_config() else {
            return false;
        };
        let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("port 8059 is free");
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                serve(connection, &config);
            }
        });
        true
    })
}

/// A TLS server with the fixture certificate: `None` (with a note on
/// stderr) when it is not there.
pub fn tls_config() -> Option<Arc<rustls::ServerConfig>> {
    let (Some(cert), Some(key)) = (
        upstream_fixture("Fixtures/tls/server.crt"),
        upstream_fixture("Fixtures/tls/server.key"),
    ) else {
        return None;
    };
    let certs = CertificateDer::pem_file_iter(cert)
        .expect("server.crt opens")
        .collect::<Result<Vec<_>, _>>()
        .expect("server.crt parses");
    let key = PrivateKeyDer::from_pem_file(key).expect("server.key parses");
    let provider = ring_provider();
    // The fixture is an X.509 v1 certificate, which `with_single_cert`
    // refuses to check against the key; OpenSSL serves it as it is.
    let key = provider
        .key_provider
        .load_private_key(key)
        .expect("server.key is a supported key");
    let resolver = Arc::new(FixtureCert(Arc::new(rustls::sign::CertifiedKey::new(
        certs, key,
    ))));
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("TLS versions")
        .with_no_client_auth()
        .with_cert_resolver(resolver);
    Some(Arc::new(config))
}

/// Serves the fixture certificate to every client.
#[derive(Debug)]
struct FixtureCert(Arc<rustls::sign::CertifiedKey>);

impl rustls::server::ResolvesServerCert for FixtureCert {
    fn resolve(
        &self,
        _client_hello: rustls::server::ClientHello<'_>,
    ) -> Option<Arc<rustls::sign::CertifiedKey>> {
        Some(Arc::clone(&self.0))
    }
}

#[expect(
    deprecated,
    reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
)]
fn ring_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn serve(mut connection: TcpStream, config: &Arc<rustls::ServerConfig>) {
    let mut first = [0_u8; 1];
    // stream_socket_recvfrom($conn, 1, STREAM_PEEK).
    let tls = matches!(connection.peek(&mut first), Ok(1) if first[0] == 0x16);

    if tls {
        let Ok(server) = rustls::ServerConnection::new(Arc::clone(config)) else {
            return;
        };
        let mut stream = rustls::StreamOwned::new(server, connection);
        if read_headers(&mut stream).is_none() {
            return;
        }
        let answer = format!(
            "HTTP/1.1 301 Moved Permanently\r\nLocation: http://127.0.0.1:{PORT}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(answer.as_bytes());
        stream.conn.send_close_notify();
        let _ = stream.flush();
    } else {
        let Some(headers) = read_headers(&mut connection) else {
            return;
        };
        let body = serde_json::Value::Object(
            headers
                .into_iter()
                .map(|(k, v)| (k, serde_json::Value::String(v)))
                .collect(),
        )
        .to_string();
        let answer = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = connection.write_all(answer.as_bytes());
    }
}

/// The request headers, by lower-case name; `None` when the client went
/// away (PHP's failed handshake).
pub fn read_headers(stream: &mut impl Read) -> Option<Vec<(String, String)>> {
    let mut reader = BufReader::new(stream);
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return Some(headers);
        }
        let line = line.trim();
        if line.is_empty() {
            return Some(headers);
        }
        if let Some((name, value)) = line.split_once(':') {
            let name = name.to_ascii_lowercase();
            let value = value.trim().to_owned();
            match headers.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = value,
                None => headers.push((name, value)),
            }
        }
    }
}

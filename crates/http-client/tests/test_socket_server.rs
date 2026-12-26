//! Port of TestSocketServer.php and of the scripts it runs: servers that
//! answer what PHP's built-in server cannot.
//!
//! PHP starts a script in a process; here each server runs on threads of
//! the test process, once, with upstream's `Fixtures/tls` certificate
//! (from `upstream/`, see [`crate::php::upstream_fixture`]) where it
//! speaks TLS. `tls/proxy-server.php` is [`crate::test_proxy_server`].
//!
//! Upstream: symfony/http-client Tests/TestSocketServer.php Tests/Fixtures/tls/redirect-server.php Tests/Fixtures/trailers/server.php Tests/Fixtures/h2c/server.php

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Once, OnceLock};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::php::upstream_fixture;

const REDIRECT_PORT: u16 = 8059;
const TRAILERS_PORT: u16 = 8061;
const HTTP2_PORT: u16 = 8062;

/// `TestSocketServer::start('tls/redirect-server.php', 8059)`: `false`
/// (with a note on stderr) when the fixture certificate is not there.
pub fn start_tls_redirect() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        let Some(config) = tls_config() else {
            return false;
        };
        listen(REDIRECT_PORT, move |connection| {
            redirect(connection, &config);
        });
        true
    })
}

/// `TestSocketServer::start('trailers/server.php', 8061)`.
pub fn start_trailers() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        listen(TRAILERS_PORT, |connection| {
            trailers(connection);
        });
    });
}

/// `TestSocketServer::start('h2c/server.php', 8062)`.
pub fn start_http2() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        // Clients keep their connections open: one thread each.
        listen(HTTP2_PORT, |connection| {
            std::thread::spawn(move || http2(connection));
        });
    });
}

fn listen(port: u16, serve: impl Fn(TcpStream) + Send + 'static) {
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("the port is free");
    std::thread::spawn(move || {
        for connection in listener.incoming().flatten() {
            serve(connection);
        }
    });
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

/// `redirect-server.php`: TLS requests to `/` are redirected to the plain
/// URL of the same host and port, plain requests to `/upgrade` to the TLS
/// URL `/echo`; other requests get their headers as JSON.
fn redirect(mut connection: TcpStream, config: &Arc<rustls::ServerConfig>) {
    let mut first = [0_u8; 1];
    // stream_socket_recvfrom($conn, 1, STREAM_PEEK).
    let tls = matches!(connection.peek(&mut first), Ok(1) if first[0] == 0x16);

    if tls {
        let Ok(server) = rustls::ServerConnection::new(Arc::clone(config)) else {
            return;
        };
        let mut stream = rustls::StreamOwned::new(server, connection);
        if answer_redirect(&mut stream, true).is_some() {
            stream.conn.send_close_notify();
            let _ = stream.flush();
        }
    } else {
        let _ = answer_redirect(&mut connection, false);
    }
}

/// `None` when the client went away (PHP's failed handshake).
fn answer_redirect(stream: &mut (impl Read + Write), tls: bool) -> Option<()> {
    let (path, headers) = {
        let mut reader = BufReader::new(&mut *stream);
        let path = read_path(&mut reader)?;
        let headers = read_headers(&mut reader)?;
        let length = headers
            .iter()
            .find(|(name, _)| "content-length" == name)
            .and_then(|(_, length)| length.parse().ok())
            .unwrap_or(0);
        std::io::copy(&mut (&mut reader).take(length), &mut std::io::sink()).ok()?;
        (path, headers)
    };

    let location = match (tls, path.as_str()) {
        (true, "/") => Some(format!("http://127.0.0.1:{REDIRECT_PORT}/")),
        (false, "/upgrade") => Some(format!("https://127.0.0.1:{REDIRECT_PORT}/echo")),
        _ => None,
    };
    let answer = if let Some(location) = location {
        format!(
            "HTTP/1.1 301 Moved Permanently\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    } else {
        let headers: serde_json::Map<_, _> = headers
            .into_iter()
            .map(|(name, value)| (name, value.into()))
            .collect();
        let body = serde_json::Value::Object(headers).to_string();
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    };
    stream.write_all(answer.as_bytes()).ok()
}

/// `trailers/server.php`: chunked bodies followed by trailer fields.
fn trailers(mut connection: TcpStream) -> Option<()> {
    let path = {
        let mut reader = BufReader::new(&mut connection);
        let path = read_path(&mut reader)?;
        read_headers(&mut reader)?;
        path
    };
    let chunked = |head: &str, tail: &str| {
        format!(
            "HTTP/1.1 {head}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\nhello\r\n0\r\n{tail}"
        )
    };
    let answer = match path.as_str() {
        "/trailers" => chunked(
            "200 OK\r\nTrailer: grpc-status, x-repeat",
            "grpc-status: 0\r\nx-repeat: a\r\nX-Repeat: b\r\n\r\n",
        ),
        "/trailers-500" => chunked("500 Internal Server Error", "grpc-status: 13\r\n\r\n"),
        "/no-trailers" => chunked("200 OK", "\r\n"),
        "/content-length" => {
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello".to_owned()
        }
        "/redirect" => chunked("302 Found\r\nLocation: /trailers", "x-redirect: 1\r\n\r\n"),
        "/broken" => {
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\nhel"
                .to_owned()
        }
        "/unterminated-trailers" => chunked("200 OK", "grpc-status: 0\r\n"),
        "/truncated-trailers" => chunked("200 OK", "grpc-status: 0\r\ngrpc-mess"),
        "/oversized-trailers" => chunked(
            "200 OK",
            &format!("grpc-status: 0\r\nx-big: {}\r\n\r\n", "a".repeat(20000)),
        ),
        _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
    };
    connection.write_all(answer.as_bytes()).ok()
}

/// A frame of HTTP/2.
fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).expect("a short payload");
    let mut frame = length.to_be_bytes()[1..].to_vec();
    frame.extend([kind, flags]);
    frame.extend(stream.to_be_bytes());
    frame.extend(payload);
    frame
}

/// `h2c/server.php`: cleartext HTTP/2 with prior knowledge only, like gRPC
/// servers. It sends its SETTINGS frame first, closes connections that do
/// not start with the HTTP/2 preface, and echoes the body of each request.
/// `None` when the client went away.
fn http2(mut connection: TcpStream) -> Option<()> {
    const PREFACE: &[u8; 24] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
    const DATA: u8 = 0;
    const HEADERS: u8 = 1;
    const SETTINGS: u8 = 4;
    const ACK: u8 = 1;
    const END_STREAM: u8 = 1;
    const END_HEADERS: u8 = 4;

    connection.write_all(&frame(SETTINGS, 0, 0, b"")).ok()?;
    let mut preface = [0; 24];
    connection.read_exact(&mut preface).ok()?;
    if &preface != PREFACE {
        return None;
    }

    let mut bodies: HashMap<u32, Vec<u8>> = HashMap::new();
    loop {
        let mut head = [0; 9];
        connection.read_exact(&mut head).ok()?;
        let [l1, l2, l3, kind, flags, s1, s2, s3, s4] = head;
        let length = u32::from_be_bytes([0, l1, l2, l3]);
        let stream = u32::from_be_bytes([s1, s2, s3, s4]);
        let mut payload = vec![0; usize::try_from(length).ok()?];
        connection.read_exact(&mut payload).ok()?;

        if SETTINGS == kind && 0 == flags & ACK {
            connection.write_all(&frame(SETTINGS, ACK, 0, b"")).ok()?;
        } else if DATA == kind {
            bodies.entry(stream).or_default().extend(payload);
        }

        if [DATA, HEADERS].contains(&kind) && 0 != flags & END_STREAM {
            // A HEADERS frame holding only ":status: 200" from the HPACK static table, then the echoed body
            let body = bodies.remove(&stream).unwrap_or_default();
            let mut answer = frame(HEADERS, END_HEADERS, stream, b"\x88");
            answer.extend(frame(DATA, END_STREAM, stream, &body));
            connection.write_all(&answer).ok()?;
        }
    }
}

/// `explode(' ', (string) fgets($conn))[1] ?? '/'`; `None` when the client
/// went away.
fn read_path(reader: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    Some(line.split(' ').nth(1).unwrap_or("/").to_owned())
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

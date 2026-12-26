//! Port of Fixtures/tls/proxy-server.php: a proxy on 127.0.0.1:8069 that
//! accepts `CONNECT` with the credentials `user:pass` only, and plays the
//! origin itself: it answers the tunneled TLS request with its headers as
//! JSON.
//!
//! PHP starts the script in a process; here it runs on a thread of the
//! test process, with the certificate of [`crate::test_socket_server`].
//!
//! Upstream: symfony/http-client Tests/Fixtures/tls/proxy-server.php

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, OnceLock};
use std::thread;

use rustls::{ServerConfig, ServerConnection, StreamOwned};

use crate::test_socket_server::{read_headers, tls_config};

pub const PORT: u16 = 8069;

const PROXY_AUTHENTICATION_REQUIRED: &[u8] = b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

/// Starts the server once: `false` (with a note on stderr) when the
/// fixture certificate is not there.
pub fn start() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        let Some(config) = tls_config() else {
            return false;
        };
        let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("port 8069 is free");
        thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                // The client may go away at any time.
                let _ = serve(connection, &config);
            }
        });
        true
    })
}

fn serve(mut connection: TcpStream, config: &Arc<ServerConfig>) -> Option<()> {
    let mut request = String::new();
    let headers = {
        let mut reader = BufReader::new(&mut connection);
        reader.read_line(&mut request).ok()?;
        read_headers(&mut reader)?
    };
    let authorized = headers
        .iter()
        .any(|(name, value)| "proxy-authorization" == name && "Basic dXNlcjpwYXNz" == value);
    if !request.starts_with("CONNECT ") || !authorized {
        return connection.write_all(PROXY_AUTHENTICATION_REQUIRED).ok();
    }
    connection
        .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
        .ok()?;

    let server = ServerConnection::new(Arc::clone(config)).ok()?;
    let mut stream = StreamOwned::new(server, connection);
    let headers: serde_json::Map<_, _> = read_headers(&mut BufReader::new(&mut stream))?
        .into_iter()
        .map(|(name, value)| (name, value.into()))
        .collect();
    let body = serde_json::Value::Object(headers).to_string();
    let answer = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(answer.as_bytes()).ok()?;
    stream.conn.send_close_notify();
    stream.flush().ok()
}

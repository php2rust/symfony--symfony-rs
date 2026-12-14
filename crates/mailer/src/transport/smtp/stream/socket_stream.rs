//! Port of Symfony\Component\Mailer\Transport\Smtp\Stream\SocketStream.php:
//! a TCP connection, with TLS from the start (`ssl://`) or after STARTTLS.
//!
//! PHP opens it with `stream_socket_client()` and a stream context; here
//! it is a `TcpStream` (bound to the source IP with `socket2`) and
//! OpenSSL through the `openssl` crate, as PHP's ext-openssl. Of the
//! context's `ssl` options, `verify_peer`, `verify_peer_name`,
//! `peer_name`, `allow_self_signed`, `cafile`, `capath`, `local_cert`,
//! `local_pk`, `passphrase`, `ciphers` and `peer_fingerprint` are read;
//! the others are kept in [`SocketStream::get_stream_options`] only. The
//! warnings PHP turns into the `TransportException` are written as PHP
//! writes them (recorded from PHP 8.4.27).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Stream/SocketStream.php

use std::any::Any;
use std::fmt::{self, Write as _};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use openssl::hash::MessageDigest;
use openssl::ssl::{SslConnector, SslFiletype, SslMethod, SslStream, SslVerifyMode};
use php_value::array::Key;
use php_value::{PhpArray, Value};
use socket2::{Domain, Socket, Type};

use super::abstract_stream::{AbstractStream, Stream, StreamIo, error_text, socket_readable};
use crate::exception::{Error, Result};

/// PHP's `default_socket_timeout` (60 in the default php.ini).
const DEFAULT_SOCKET_TIMEOUT: f64 = 60.0;

/// The open connection: plain, or wrapped in TLS.
enum Connection {
    Plain(TcpStream),
    Tls(Box<SslStream<TcpStream>>),
}

impl StreamIo for Connection {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(socket) => Write::write(socket, bytes),
            Self::Tls(tls) => tls.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(socket) => Write::flush(socket),
            Self::Tls(tls) => tls.flush(),
        }
    }

    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(socket) => Read::read(socket, buffer),
            Self::Tls(tls) => tls.read(buffer),
        }
    }

    fn poll_readable(&mut self) -> bool {
        match self {
            Self::Plain(socket) => socket_readable(socket),
            Self::Tls(tls) => tls.ssl().pending() > 0 || socket_readable(tls.get_ref()),
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

/// `final class SocketStream extends AbstractStream`.
pub struct SocketStream {
    base: AbstractStream,
    url: String,
    host: String,
    port: i64,
    timeout: Option<f64>,
    tls: bool,
    source_ip: Option<String>,
    stream_context_options: PhpArray,
}

impl Default for SocketStream {
    fn default() -> Self {
        Self {
            base: AbstractStream::new(),
            url: String::new(),
            host: "localhost".to_owned(),
            port: 465,
            timeout: None,
            tls: true,
            source_ip: None,
            stream_context_options: PhpArray::new(),
        }
    }
}

impl fmt::Debug for SocketStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocketStream")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("timeout", &self.timeout)
            .field("tls", &self.tls)
            .field("source_ip", &self.source_ip)
            .field("stream_context_options", &self.stream_context_options)
            .finish_non_exhaustive()
    }
}

/// `$options['ssl'][$name]`.
fn ssl_option<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    match options.get(&Key::from("ssl")) {
        Some(Value::Array(ssl)) => ssl.get(&Key::from(name)).filter(|v| !v.is_null()),
        _ => None,
    }
}

/// The text of an OpenSSL error stack, as PHP's warnings list it.
fn openssl_errors(stack: &openssl::error::ErrorStack) -> String {
    stack
        .errors()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

impl SocketStream {
    /// `SocketStream::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Transport\\Smtp\\Stream\\SocketStream";

    /// `new SocketStream()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `setTimeout()`.
    #[must_use]
    pub fn with_timeout(mut self, timeout: f64) -> Self {
        self.set_timeout(timeout);
        self
    }

    /// `setTimeout()`.
    pub fn set_timeout(&mut self, timeout: f64) {
        self.timeout = Some(timeout);
    }

    /// `getTimeout()`: `default_socket_timeout` when not set.
    pub fn get_timeout(&self) -> f64 {
        self.timeout.unwrap_or(DEFAULT_SOCKET_TIMEOUT)
    }

    /// `setHost()`: a literal IPv6 address in square brackets.
    #[must_use]
    pub fn with_host(mut self, host: &str) -> Self {
        host.clone_into(&mut self.host);
        self
    }

    /// `getHost()`.
    pub fn get_host(&self) -> &str {
        &self.host
    }

    /// `setPort()`.
    #[must_use]
    pub fn with_port(mut self, port: i64) -> Self {
        self.port = port;
        self
    }

    /// `getPort()`.
    pub fn get_port(&self) -> i64 {
        self.port
    }

    /// `disableTls()`: no TLS at connection (STARTTLS may follow).
    #[must_use]
    pub fn without_tls(mut self) -> Self {
        self.tls = false;
        self
    }

    /// `setStreamOptions()`.
    pub fn set_stream_options(&mut self, options: PhpArray) {
        self.stream_context_options = options;
    }

    /// `getStreamOptions()`.
    pub fn get_stream_options(&self) -> &PhpArray {
        &self.stream_context_options
    }

    /// `setSourceIp()`: an IPv6 address in square brackets.
    pub fn set_source_ip(&mut self, ip: &str) {
        self.source_ip = Some(ip.to_owned());
    }

    /// `getSourceIp()`.
    pub fn get_source_ip(&self) -> Option<&str> {
        self.source_ip.as_deref()
    }

    /// The context options `initialize()` builds: `socket.bindto`, the
    /// stream options merged over it (`array_merge()`), and the
    /// `ssl.crypto_method` default.
    fn context_options(&self) -> PhpArray {
        let mut options = PhpArray::new();
        if let Some(ip) = self
            .source_ip
            .as_deref()
            .filter(|ip| !ip.is_empty() && *ip != "0")
        {
            let mut socket = PhpArray::new();
            socket.insert("bindto", Value::string(format!("{ip}:0")));
            options.insert("socket", Value::Array(socket));
        }
        for (key, value) in self.stream_context_options.iter() {
            options.insert(key.clone(), value.clone());
        }
        let mut ssl = match options.get(&Key::from("ssl")) {
            Some(Value::Array(ssl)) => ssl.clone(),
            _ => PhpArray::new(),
        };
        if ssl
            .get(&Key::from("crypto_method"))
            .is_none_or(Value::is_null)
        {
            // STREAM_CRYPTO_METHOD_TLS_CLIENT | TLSv1_2_CLIENT | TLSv1_1_CLIENT
            ssl.insert("crypto_method", Value::Int(121));
        }
        options.insert("ssl", Value::Array(ssl));
        options
    }

    /// The TLS connector of the `ssl` context options.
    fn connector(options: &PhpArray) -> std::result::Result<SslConnector, String> {
        let mut builder =
            SslConnector::builder(SslMethod::tls_client()).map_err(|e| openssl_errors(&e))?;
        let flag =
            |name: &str, default: bool| ssl_option(options, name).map_or(default, Value::is_truthy);
        if let Some(cafile) = ssl_option(options, "cafile").and_then(Value::to_php_string) {
            let path = cafile.to_string_lossy().into_owned();
            builder
                .set_ca_file(&path)
                .map_err(|_| format!("no valid certs found cafile stream: `{path}'"))?;
        }
        if let Some(capath) = ssl_option(options, "capath").and_then(Value::to_php_string) {
            let path = capath.to_string_lossy().into_owned();
            builder
                .load_verify_locations(None, Some(std::path::Path::new(&path)))
                .map_err(|e| openssl_errors(&e))?;
        }
        if let Some(cert) = ssl_option(options, "local_cert").and_then(Value::to_php_string) {
            let path = cert.to_string_lossy().into_owned();
            builder
                .set_certificate_chain_file(&path)
                .map_err(|_| format!("Unable to set local cert chain file `{path}'; Check that your cafile/capath settings include details of your certificate and its issuer"))?;
            let key = ssl_option(options, "local_pk")
                .and_then(Value::to_php_string)
                .map_or_else(|| path.clone(), |k| k.to_string_lossy().into_owned());
            builder
                .set_private_key_file(&key, SslFiletype::PEM)
                .map_err(|_| format!("Unable to set private key file `{key}'"))?;
        }
        if let Some(ciphers) = ssl_option(options, "ciphers").and_then(Value::to_php_string) {
            builder
                .set_cipher_list(&ciphers.to_string_lossy())
                .map_err(|_| "Failed setting cipher list".to_owned())?;
        }
        if !flag("verify_peer", true) {
            builder.set_verify(SslVerifyMode::NONE);
        } else if flag("allow_self_signed", false) {
            builder.set_verify_callback(SslVerifyMode::PEER, |ok, context| {
                // X509_V_ERR_DEPTH_ZERO_SELF_SIGNED_CERT
                ok || context.error().as_raw() == 18
            });
        }
        Ok(builder.build())
    }

    /// TLS over `socket` (`stream_socket_enable_crypto()`).
    fn handshake(
        &self,
        socket: TcpStream,
        options: &PhpArray,
    ) -> std::result::Result<SslStream<TcpStream>, String> {
        let connector = Self::connector(options)?;
        let mut config = connector.configure().map_err(|e| openssl_errors(&e))?;
        let verify_name = ssl_option(options, "verify_peer_name").is_none_or(Value::is_truthy)
            && ssl_option(options, "verify_peer").is_none_or(Value::is_truthy);
        config.set_verify_hostname(verify_name);
        let peer_name = ssl_option(options, "peer_name")
            .and_then(Value::to_php_string)
            .map_or_else(
                || self.host.trim_matches(['[', ']']).to_owned(),
                |n| n.to_string_lossy().into_owned(),
            );
        let stream = config
            .connect(&peer_name, socket)
            .map_err(|error| match error {
                openssl::ssl::HandshakeError::SetupFailure(stack) => openssl_errors(&stack),
                openssl::ssl::HandshakeError::Failure(mid)
                | openssl::ssl::HandshakeError::WouldBlock(mid) => {
                    let errors = mid
                        .error()
                        .ssl_error()
                        .map_or_else(String::new, openssl_errors);
                    format!("SSL operation failed with code 1. OpenSSL Error messages:\n{errors}")
                }
            })?;
        if let Some(expected) = ssl_option(options, "peer_fingerprint") {
            Self::check_fingerprint(&stream, expected)?;
        }
        Ok(stream)
    }

    /// `peer_fingerprint`: a hash (`md5` for 32 digits, `sha1` for 40) or
    /// an array of algorithm and hash.
    fn check_fingerprint(
        stream: &SslStream<TcpStream>,
        expected: &Value,
    ) -> std::result::Result<(), String> {
        let certificate = stream
            .ssl()
            .peer_certificate()
            .ok_or_else(|| "peer_fingerprint match failure".to_owned())?;
        let matches = |algorithm: &str, hash: &[u8]| {
            let digest = match algorithm {
                "md5" => MessageDigest::md5(),
                "sha1" => MessageDigest::sha1(),
                "sha256" => MessageDigest::sha256(),
                _ => return false,
            };
            certificate.digest(digest).is_ok_and(|d| {
                let hex = d.iter().fold(String::new(), |mut hex, b| {
                    let _ = write!(hex, "{b:02x}");
                    hex
                });
                hex.as_bytes().eq_ignore_ascii_case(hash)
            })
        };
        let ok = match expected {
            Value::Array(hashes) => hashes.iter().all(|(algorithm, hash)| {
                hash.to_php_string().is_some_and(|h| {
                    matches(&String::from_utf8_lossy(&algorithm.bytes()), h.as_bytes())
                })
            }),
            value => value.to_php_string().is_some_and(|hash| {
                let hash = hash.as_bytes();
                match hash.len() {
                    32 => matches("md5", hash),
                    40 => matches("sha1", hash),
                    _ => false,
                }
            }),
        };
        if ok {
            Ok(())
        } else {
            Err("peer_fingerprint match failure".to_owned())
        }
    }

    /// The TCP connection, bound to the source IP.
    fn connect(&self, options: &PhpArray) -> std::result::Result<TcpStream, String> {
        let host = self.host.trim_matches(['[', ']']);
        let port = u16::try_from(self.port).unwrap_or_default();
        let addresses: Vec<SocketAddr> = (host, port).to_socket_addrs().map_err(|error| {
            let text = error_text(&error);
            let text = text
                .strip_prefix("failed to lookup address information: ")
                .unwrap_or(&text)
                .to_owned();
            format!("stream_socket_client(): php_network_getaddresses: getaddrinfo for {host} failed: {text}")
        })?
        .collect();
        let bind = match options.get(&Key::from("socket")) {
            Some(Value::Array(socket)) => socket
                .get(&Key::from("bindto"))
                .and_then(Value::to_php_string)
                .map(|b| b.to_string_lossy().into_owned()),
            _ => None,
        };
        let timeout = Duration::try_from_secs_f64(self.get_timeout())
            .ok()
            .filter(|d| !d.is_zero());
        let mut last = None;
        for address in addresses {
            match Self::connect_one(address, bind.as_deref(), timeout) {
                Ok(socket) => return Ok(socket),
                Err(error) => last = Some(error),
            }
        }
        let reason = last.map_or_else(|| "Connection refused".to_owned(), |e| error_text(&e));
        Err(format!(
            "stream_socket_client(): Unable to connect to {} ({reason})",
            self.url
        ))
    }

    fn connect_one(
        address: SocketAddr,
        bind: Option<&str>,
        timeout: Option<Duration>,
    ) -> io::Result<TcpStream> {
        let socket = Socket::new(Domain::for_address(address), Type::STREAM, None)?;
        if let Some(bind) = bind {
            let (ip, port) = bind.rsplit_once(':').unwrap_or((bind, "0"));
            let ip = ip.trim_matches(['[', ']']);
            if let (Ok(ip), Ok(port)) = (ip.parse::<std::net::IpAddr>(), port.parse::<u16>()) {
                socket.bind(&SocketAddr::new(ip, port).into())?;
            }
        }
        match timeout {
            Some(timeout) => socket.connect_timeout(&address.into(), timeout)?,
            None => socket.connect(&address.into())?,
        }
        Ok(socket.into())
    }
}

impl Stream for SocketStream {
    fn base(&mut self) -> &mut AbstractStream {
        &mut self.base
    }

    fn initialize(&mut self) -> Result<()> {
        self.url = format!("{}:{}", self.host, self.port);
        if self.tls {
            self.url = format!("ssl://{}", self.url);
        }
        let options = self.context_options();
        let fail = |message: String| {
            Error::transport(format!(
                "Connection could not be established with host \"{}\": {message}",
                self.url
            ))
        };
        let socket = self.connect(&options).map_err(fail)?;
        let timeout = Duration::try_from_secs_f64(self.get_timeout())
            .ok()
            .filter(|d| !d.is_zero());
        let _ = socket.set_read_timeout(timeout);
        let _ = socket.set_write_timeout(timeout);
        let connection = if self.tls {
            Connection::Tls(Box::new(self.handshake(socket, &options).map_err(fail)?))
        } else {
            Connection::Plain(socket)
        };
        self.base.set_io(Box::new(connection));
        Ok(())
    }

    fn read_connection_description(&self) -> String {
        self.url.clone()
    }

    fn disable_tls(&mut self) {
        self.tls = false;
    }

    fn is_tls(&self) -> bool {
        self.tls
    }

    fn set_host(&mut self, host: &str) {
        host.clone_into(&mut self.host);
    }

    fn set_port(&mut self, port: i64) {
        self.port = port;
    }

    fn start_tls(&mut self) -> Result<bool> {
        let fail = |message: String| {
            Error::transport(format!("Unable to connect with STARTTLS: {message}"))
        };
        let Some(io) = self.base.take_io() else {
            return Err(fail(
                "stream_socket_enable_crypto(): supplied resource is not a valid stream resource"
                    .to_owned(),
            ));
        };
        let connection = io
            .into_any()
            .downcast::<Connection>()
            .map_err(|_| fail("not a socket".to_owned()))?;
        let socket = match *connection {
            Connection::Plain(socket) => socket,
            tls @ Connection::Tls(_) => {
                self.base.set_io(Box::new(tls));
                return Ok(true);
            }
        };
        let options = self.context_options();
        let tls = self
            .handshake(socket, &options)
            .map_err(|m| fail(format!("stream_socket_enable_crypto(): {m}")))?;
        self.base.set_io(Box::new(Connection::Tls(Box::new(tls))));
        Ok(true)
    }

    fn terminate(&mut self) -> Result<()> {
        self.base.terminate();
        Ok(())
    }
}

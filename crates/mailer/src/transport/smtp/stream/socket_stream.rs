//! Port of Symfony\Component\Mailer\Transport\Smtp\Stream\SocketStream.php:
//! a TCP connection, with TLS from the start (`ssl://`) or after STARTTLS.
//!
//! PHP opens it with `stream_socket_client()` and a stream context; here
//! it is a `TcpStream` (bound to the source IP with `socket2`) and the TLS
//! of compatibility-tools' module `http_stream`, which reads the context's
//! `ssl` options and gives PHP's warnings; the first one becomes the
//! `TransportException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Stream/SocketStream.php

use std::any::Any;
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use php2rs_compatibility_tools::http_stream::{TlsStream, enable_crypto};
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::stream::{StreamError, stream_context_create};
use php2rs_compatibility_tools::value::{PhpArray, Value, error_handler};
use socket2::{Domain, Socket, Type};

use super::abstract_stream::{AbstractStream, Stream, StreamIo, error_text, socket_readable};
use crate::exception::{Error, Result};

/// PHP's `default_socket_timeout` (60 in the default php.ini).
const DEFAULT_SOCKET_TIMEOUT: f64 = 60.0;

/// The open connection: plain, or wrapped in TLS.
enum Connection {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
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
            // PHP reads an end when the server closes without TLS's message
            Self::Tls(tls) => match tls.read(buffer) {
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(0),
                result => result,
            },
        }
    }

    fn poll_readable(&mut self) -> bool {
        match self {
            Self::Plain(socket) => socket_readable(socket),
            Self::Tls(tls) => tls.is_ready(),
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

/// `stream_socket_enable_crypto()`, or what `stream_socket_client()` does
/// for `ssl://`: the error is PHP's first warning, with the name of
/// `function`. `None` is PHP's `false` without a warning, as for a
/// `ciphers` list that OpenSSL rejects.
fn encrypt(
    socket: TcpStream,
    host: &str,
    options: &PhpArray,
    timeout: Option<Duration>,
    function: &str,
) -> std::result::Result<Option<Connection>, String> {
    let host = host.trim_matches(['[', ']']);
    let (encrypted, warnings) = error_handler::collect(|| {
        let context = stream_context_create(options)?;
        enable_crypto(socket, host.as_bytes(), &context, timeout, function)
    });
    if let Some(warning) = warnings.first() {
        return Err(warning.message.to_string_lossy().into_owned());
    }
    match encrypted {
        Ok(Some(tls)) => {
            // The handshake has left the socket without limits
            let _ = tls.socket().set_read_timeout(timeout);
            let _ = tls.socket().set_write_timeout(timeout);
            Ok(Some(Connection::Tls(Box::new(tls))))
        }
        Ok(None) => Ok(None),
        Err(StreamError::Thrown(thrown)) => Err(thrown.message.to_string_lossy().into_owned()),
        Err(StreamError::Unsupported(what)) => {
            Err(format!("{} is not supported by this port.", what.0))
        }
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

    /// The timeout; `None` waits without an end.
    fn timeout_duration(&self) -> Option<Duration> {
        Duration::try_from_secs_f64(self.get_timeout())
            .ok()
            .filter(|timeout| !timeout.is_zero())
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
        let timeout = self.timeout_duration();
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
        let timeout = self.timeout_duration();
        let _ = socket.set_read_timeout(timeout);
        let _ = socket.set_write_timeout(timeout);
        let connection = if self.tls {
            encrypt(
                socket,
                &self.host,
                &options,
                timeout,
                "stream_socket_client",
            )
            .and_then(|tls| {
                let failed = || "stream_socket_client(): Failed to enable crypto".to_owned();
                tls.ok_or_else(failed)
            })
            .map_err(fail)?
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
        let timeout = self.timeout_duration();
        let function = "stream_socket_enable_crypto";
        let connection = encrypt(socket, &self.host, &options, timeout, function).map_err(fail)?;
        let is_encrypted = connection.is_some();
        if let Some(connection) = connection {
            self.base.set_io(Box::new(connection));
        }
        Ok(is_encrypted)
    }

    fn terminate(&mut self) -> Result<()> {
        self.base.terminate();
        Ok(())
    }
}

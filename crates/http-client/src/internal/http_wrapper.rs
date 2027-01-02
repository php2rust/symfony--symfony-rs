//! PHP's `http://` and `https://` stream wrapper, as `NativeHttpClient`
//! uses it: `fopen($url, 'r', false, $context)` with `follow_location`
//! off, `ignore_errors` on and `auto_decode` off, then non-blocking reads.
//!
//! Written from PHP 8.4.27's answers (`tests/data/native_wrapper.json`,
//! recorded by `scripts/record.sh http-client-native-wrapper` from
//! `oracle/recorders/http_client_native_wrapper.php`) and the PHP manual's
//! context options; no PHP source code is used (PLAN.md decision 8). What
//! the recordings show, and this wrapper does:
//!
//! - The request line is `METHOD target HTTP/<protocol_version>`: the path
//!   and query, or the whole URL through a proxy with `request_fulluri`.
//! - Headers go in this order: `Host` (when the `header` option has none),
//!   `Connection: close` (when it has none), `Content-Length` (for a body,
//!   when it has none), the `header` option's lines, then
//!   `Content-Type: application/x-www-form-urlencoded` (for a body, when it
//!   has none), with PHP's notice. The body follows.
//! - The answer's head ends at an empty line (CRLF or LF). Interim `1xx`
//!   answers are skipped. Each header line loses its trailing white space;
//!   a line that starts with a space or a tab continues the previous one,
//!   joined by one space. The lines, status line first, are
//!   `wrapper_data`. A head that does not arrive within `timeout` seconds
//!   ends where the reading stopped.
//! - The body is passed on as it arrives: chunked bodies stay chunked and
//!   gzip bodies stay compressed.
//! - An answer without a status line fails with `HTTP request failed!`; a
//!   connection that fails gives the system's reason (`Connection
//!   refused`). Messages are `fopen(<url>): Failed to open stream: <reason>`.
//! - Notifications: `CONNECT` once connected, then `PROGRESS` with the
//!   bytes read so far and the `Content-Length` (0 when there is none),
//!   once when the head is read and after each read.
//!
//! HTTPS is TLS 1.2 or 1.3 (PHP's OpenSSL also offers older versions;
//! `crypto_method` only chooses between these two). The handshake and the
//! checks of the other side are compatibility-tools' `enable_crypto()`
//! (module `http_stream`), which decides as PHP's recorded answers do for
//! the `ssl` options `verify_peer`, `verify_peer_name`, `peer_name`,
//! `cafile`, `capath`, `local_cert`, `local_pk`, `peer_fingerprint`,
//! `allow_self_signed`, `crypto_method` and `capture_peer_cert_chain`
//! (kept here as DER bytes). So an authority counts only while it is
//! valid, is one and may sign, `capath` takes the files with OpenSSL's
//! hashed names, and the name is checked also without `verify_peer`.
//! Without `cafile` and `capath` the system's store counts. `ciphers` and
//! `passphrase` are not supported (an encrypted `local_pk` fails).
//!
//! The connection to an `ssl://` proxy is encrypted with the same options:
//! the proxy's certificate has to be trusted and be for the proxy's host
//! (or for `peer_name`).
//!
//! A connection that TLS refuses fails with PHP's warnings in PHP's order
//! (`tests/tls_trust_test.rs`): the one of TLS (`fopen(): SSL operation
//! failed with code 1. ...` for the certificate, `fopen(): Peer
//! certificate ...` for its name), `fopen(): Failed to enable crypto`,
//! then `fopen(<url>): Failed to open stream: operation failed`. After a
//! proxy's tunnel the last two are one: `fopen(<url>): Failed to open
//! stream: Cannot connect to HTTPS server through proxy`.
//!
//! Not copied: in a proxy's tunnel PHP offers TLS 1.0 to 1.2 whatever
//! `crypto_method` says, and this wrapper offers what `crypto_method`
//! says. An `https://` URL through an `ssl://` proxy fails as in PHP, but
//! with this wrapper's own text.
//!
//! Upstream: none

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::http_stream::{OpenSslCertificate, TlsStream, enable_crypto};
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::stream::{
    Resource, StreamError, stream_context_create, stream_context_get_options,
};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, error_handler};

/// PHP's `STREAM_NOTIFY_*` events that `NativeHttpClient` listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notification {
    /// `STREAM_NOTIFY_CONNECT`.
    Connect,
    /// `STREAM_NOTIFY_PROGRESS`: bytes read so far, expected size.
    Progress {
        /// `$bytes_transferred`.
        dl_now: i64,
        /// `$bytes_max`.
        dl_size: i64,
    },
}

/// The `ssl` context options.
#[derive(Debug, Clone, Default)]
#[expect(clippy::struct_excessive_bools, reason = "PHP's ssl context options")]
pub struct SslOptions {
    /// `verify_peer`.
    pub verify_peer: bool,
    /// `verify_peer_name`.
    pub verify_peer_name: bool,
    /// `cafile`.
    pub cafile: Option<PathBuf>,
    /// `capath`.
    pub capath: Option<PathBuf>,
    /// `local_cert`.
    pub local_cert: Option<PathBuf>,
    /// `local_pk`.
    pub local_pk: Option<PathBuf>,
    /// `peer_name`: the name to check, and sent as SNI.
    pub peer_name: Option<String>,
    /// `peer_fingerprint`: a digest algorithm (as `md5`, `sha1`, `sha256`)
    /// and the expected hex digest of the leaf certificate.
    pub peer_fingerprint: Vec<(String, String)>,
    /// `allow_self_signed`: a certificate that is its own issuer needs no
    /// authority.
    pub allow_self_signed: bool,
    /// `crypto_method`: PHP's `STREAM_CRYPTO_METHOD_*` bits.
    pub crypto_method: i64,
    /// `capture_peer_cert_chain`.
    pub capture_peer_cert_chain: bool,
}

/// The `http` context options.
#[derive(Debug, Clone, Default)]
pub struct HttpContext {
    /// `protocol_version`: `1.0` or `1.1`.
    pub protocol_version: String,
    /// `method`.
    pub method: String,
    /// `content`.
    pub content: Vec<u8>,
    /// `header`.
    pub header: Vec<Vec<u8>>,
    /// `timeout`, in seconds.
    pub timeout: f64,
    /// `proxy`: `tcp://host:port` or `ssl://host:port`.
    pub proxy: Option<String>,
    /// `request_fulluri`.
    pub request_fulluri: bool,
    /// The `ssl` options.
    pub ssl: SslOptions,
    /// The `socket` option `bindto`: the local address to connect from.
    pub bindto: Option<String>,
}

/// A failed `fopen()`: PHP's warnings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenError {
    /// The last warning, which says that the stream did not open:
    /// `fopen(<url>): Failed to open stream: <reason>`.
    pub message: String,
    /// The warnings before it, in PHP's order: those of TLS, and the notice
    /// of a request that could not be sent.
    pub earlier: Vec<String>,
}

impl OpenError {
    /// `fopen(<url>): Failed to open stream: <reason>`, after the warnings
    /// `earlier`.
    fn new(url: &str, reason: &str, earlier: Vec<String>) -> Self {
        Self {
            message: format!("fopen({url}): Failed to open stream: {reason}"),
            earlier,
        }
    }

    /// The first warning: all that an error handler sees when it throws,
    /// as the one of `NativeResponse` does.
    pub fn first(&self) -> &str {
        self.earlier.first().unwrap_or(&self.message)
    }
}

/// The connection.
enum Conn {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl Conn {
    fn tcp(&self) -> &TcpStream {
        match self {
            Self::Plain(s) => s,
            Self::Tls(s) => s.socket(),
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            // PHP reads an end when the server closes without TLS's
            // closing message.
            Self::Tls(s) => match s.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(0),
                result => result,
            },
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

/// An open `http://` stream.
#[expect(clippy::struct_excessive_bools, reason = "the stream's meta data")]
pub struct HttpStream {
    conn: Conn,
    /// `stream_get_meta_data($h)['wrapper_data']`.
    pub wrapper_data: Vec<Vec<u8>>,
    /// Body bytes read with the head.
    pending: Vec<u8>,
    /// A body byte that [`closed()`](Self::closed) took from a TLS
    /// connection to see that it has not ended: the next read's first.
    peeked: Option<u8>,
    eof: bool,
    dl_now: i64,
    dl_size: i64,
    timed_out: bool,
    /// The context's `timeout`.
    timeout: f64,
    /// The peer's certificates, leaf first, with `capture_peer_cert_chain`.
    pub peer_certificate_chain: Option<Vec<Vec<u8>>>,
}

impl std::fmt::Debug for HttpStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpStream")
            .field("wrapper_data", &self.wrapper_data)
            .finish_non_exhaustive()
    }
}

/// A notification callback; an error from it ends the call (PHP lets the
/// callback's exception through `fopen()` and `fread()`).
pub type Notify<'a, E> = &'a mut dyn FnMut(Notification) -> Result<(), E>;

/// Why opening failed.
#[derive(Debug)]
pub enum Failure<E> {
    /// PHP's warnings.
    Warning(OpenError),
    /// What PHP throws for an `ssl` option: a `ValueError` for an empty
    /// `cafile`.
    Thrown(Box<Thrown>),
    /// The notification callback's error.
    Callback(E),
}

/// The parts of a URL the wrapper needs.
struct Target {
    tls: bool,
    /// The URL's `user:pass`, still encoded.
    userinfo: Option<String>,
    host: String,
    port: u16,
    authority: String,
    path_and_query: String,
}

fn parse_target(url: &str) -> Option<Target> {
    let (tls, rest) = if let Some(rest) = url.strip_prefix("https://") {
        (true, rest)
    } else {
        (false, url.strip_prefix("http://")?)
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let mut path_and_query = rest[end..].split('#').next().unwrap_or_default().to_owned();
    if !path_and_query.starts_with('/') {
        path_and_query.insert(0, '/');
    }
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    let userinfo = authority
        .rsplit_once('@')
        .map(|(userinfo, _)| userinfo.to_owned());
    let (host, port) = split_host_port(host_port, if tls { 443 } else { 80 })?;
    Some(Target {
        tls,
        userinfo,
        host,
        port,
        authority: host_port.to_owned(),
        path_and_query,
    })
}

/// `host:port`, `[v6]:port`, or a host alone with the default port.
fn split_host_port(host_port: &str, default: u16) -> Option<(String, u16)> {
    if let Some(v6) = host_port.strip_prefix('[') {
        let close = v6.find(']')?;
        let host = v6[..close].to_owned();
        let port = match v6[close + 1..].strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None => default,
        };
        return Some((host, port));
    }
    match host_port.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() => Some((host.to_owned(), port.parse().ok()?)),
        Some((host, _)) => Some((host.to_owned(), default)),
        None => Some((host_port.to_owned(), default)),
    }
}

fn has_header(headers: &[Vec<u8>], name: &str) -> bool {
    headers.iter().any(|h| {
        h.len() > name.len()
            && h[..name.len()].eq_ignore_ascii_case(name.as_bytes())
            && h[name.len()] == b':'
    })
}

fn duration(seconds: f64) -> Option<Duration> {
    (seconds > 0.0 && seconds.is_finite()).then(|| Duration::from_secs_f64(seconds))
}

/// The system's reason for a failed connection, as PHP words it.
fn reason(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::ConnectionRefused => "Connection refused".to_owned(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => "Connection timed out".to_owned(),
        io::ErrorKind::ConnectionReset => "Connection reset by peer".to_owned(),
        io::ErrorKind::HostUnreachable => "No route to host".to_owned(),
        io::ErrorKind::NetworkUnreachable => "Network is unreachable".to_owned(),
        _ => {
            let text = error.to_string();
            text.split(" (os error").next().unwrap_or(&text).to_owned()
        }
    }
}

/// The warnings of a request that stops with `left` bytes to send: PHP's
/// notice for a plain socket names them and the error, then the answer is
/// missing.
fn send_error(url: &str, conn: &Conn, left: usize, error: &io::Error) -> OpenError {
    match (conn, error.raw_os_error()) {
        (Conn::Plain(_), Some(errno)) if error.kind() != io::ErrorKind::WouldBlock => {
            let text = error.to_string();
            let text = text.split(" (os error").next().unwrap_or(&text);
            let notice = format!("fopen(): Send of {left} bytes failed with errno={errno} {text}");
            OpenError::new(url, "HTTP request failed!", vec![notice])
        }
        _ => OpenError::new(url, &reason(error), Vec::new()),
    }
}

/// The `bindto` socket option: `ip:port`, `[ip]:port`, with `0` for any
/// address.
fn bind_address(bindto: &str) -> Option<SocketAddr> {
    let (host, port) = split_host_port(bindto, 0)?;
    let ip: IpAddr = if host == "0" || host.is_empty() {
        IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)
    } else {
        host.parse().ok()?
    };
    Some(SocketAddr::new(ip, port))
}

fn connect_one(
    address: SocketAddr,
    timeout: f64,
    bindto: Option<SocketAddr>,
) -> io::Result<TcpStream> {
    let Some(local) = bindto else {
        return match duration(timeout) {
            Some(t) => TcpStream::connect_timeout(&address, t),
            None => TcpStream::connect(address),
        };
    };
    let socket = socket2::Socket::new(
        socket2::Domain::for_address(address),
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )?;
    socket.bind(&local.into())?;
    match duration(timeout) {
        Some(t) => socket.connect_timeout(&address.into(), t)?,
        None => socket.connect(&address.into())?,
    }
    Ok(socket.into())
}

fn connect(host: &str, port: u16, timeout: f64, bindto: Option<&str>) -> Result<TcpStream, String> {
    let addresses: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|_| {
            format!(
                "php_network_getaddresses: getaddrinfo for {host} failed: Name or service not known"
            )
        })?
        .collect();
    let bindto = bindto.and_then(bind_address);
    let mut last = String::from("Connection refused");
    for address in addresses {
        if bindto.is_some_and(|local| local.is_ipv4() != address.is_ipv4()) {
            continue;
        }
        match connect_one(address, timeout, bindto) {
            Ok(stream) => {
                // `tcp_nodelay` is set in NativeHttpClient's context.
                drop(stream.set_nodelay(true));
                return Ok(stream);
            }
            Err(e) => last = reason(&e),
        }
    }
    Err(last)
}

/// `fopen($url, 'r', false, $context)`.
///
/// # Errors
///
/// PHP's warning when the request cannot be sent or no answer arrives, or
/// the notification callback's error.
pub fn open<E>(
    url: &str,
    context: &HttpContext,
    notify: Notify<'_, E>,
) -> Result<HttpStream, Failure<E>> {
    let fail = |reason: &str| Failure::Warning(OpenError::new(url, reason, Vec::new()));
    let Some(target) = parse_target(url) else {
        return Err(fail("operation failed"));
    };

    let timeout = context.timeout;
    let proxy = context.proxy.as_deref().and_then(|p| {
        let (tls, rest) = if let Some(rest) = p.strip_prefix("ssl://") {
            (true, rest)
        } else {
            (false, p.strip_prefix("tcp://").unwrap_or(p))
        };
        split_host_port(rest, if tls { 443 } else { 80 }).map(|(h, port)| (tls, h, port))
    });

    let (connect_host, connect_port) = proxy.as_ref().map_or_else(
        || (target.host.clone(), target.port),
        |(_, h, p)| (h.clone(), *p),
    );
    let tcp = connect(
        &connect_host,
        connect_port,
        timeout,
        context.bindto.as_deref(),
    )
    .map_err(|r| fail(&r))?;
    if let Some(t) = duration(timeout) {
        drop(tcp.set_read_timeout(Some(t)));
        drop(tcp.set_write_timeout(Some(t)));
    }

    let mut conn = match &proxy {
        // An `ssl://` proxy shows a certificate too, for its own host.
        Some((true, host, _)) => {
            encrypt(tcp, host, &context.ssl, timeout)
                .map_err(|refused| refused.failure(url, false))?
                .0
        }
        _ => Conn::Plain(tcp),
    };
    notify(Notification::Connect).map_err(Failure::Callback)?;

    let chain = if target.tls {
        if proxy.is_some() {
            tunnel(&mut conn, &target, &context.header).map_err(|r| fail(&r))?;
        }
        let tcp = match conn {
            Conn::Plain(tcp) => tcp,
            Conn::Tls(_) => return Err(fail("TLS through an HTTPS proxy is not supported")),
        };
        let (tls_conn, peer) = encrypt(tcp, &target.host, &context.ssl, timeout)
            .map_err(|refused| refused.failure(url, proxy.is_some()))?;
        conn = tls_conn;
        peer
    } else {
        None
    };

    let request = request_bytes(context, &target, proxy.is_some());
    let mut left = request.as_slice();
    while !left.is_empty() {
        match conn.write(left) {
            Ok(written) => left = &left[written..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Failure::Warning(send_error(url, &conn, left.len(), &e))),
        }
    }
    conn.flush().map_err(|e| fail(&reason(&e)))?;

    let (wrapper_data, pending, eof, timed_out) =
        read_head(&mut conn, timeout).map_err(|r| fail(&r))?;
    if wrapper_data.is_empty() {
        return Err(fail("HTTP request failed!"));
    }

    let dl_size = wrapper_data
        .iter()
        .find_map(|line| {
            let lower = line.to_ascii_lowercase();
            let value = lower.strip_prefix(b"content-length:")?;
            std::str::from_utf8(value).ok()?.trim().parse::<i64>().ok()
        })
        .unwrap_or(0);
    let stream = HttpStream {
        conn,
        wrapper_data,
        pending,
        peeked: None,
        eof,
        dl_now: 0,
        dl_size,
        timed_out,
        timeout,
        peer_certificate_chain: chain.filter(|_| context.ssl.capture_peer_cert_chain),
    };
    notify(Notification::Progress { dl_now: 0, dl_size }).map_err(Failure::Callback)?;
    Ok(stream)
}

fn request_bytes(context: &HttpContext, target: &Target, proxied: bool) -> Vec<u8> {
    let uri = if proxied && context.request_fulluri && !target.tls {
        format!("http://{}{}", target.authority, target.path_and_query)
    } else {
        target.path_and_query.clone()
    };
    // The version is read as a float.
    let version = context
        .protocol_version
        .trim()
        .parse::<f64>()
        .unwrap_or(0.0);
    let mut head = format!("{} {} HTTP/{version:.1}\r\n", context.method, uri);
    let headers: Vec<Vec<u8>> = context
        .header
        .iter()
        .filter(|h| !h.is_empty())
        // Proxy-Authorization goes to the CONNECT request only.
        .filter(|h| {
            !(target.tls && proxied && has_header(std::slice::from_ref(h), "proxy-authorization"))
        })
        .cloned()
        .collect();
    if let Some(userinfo) = &target.userinfo
        && !has_header(&headers, "authorization")
    {
        let (user, pass) = userinfo.split_once(':').unwrap_or((userinfo, ""));
        let credentials = [
            php2rs_compatibility_tools::value::url::urldecode(user.as_bytes()),
            b":".to_vec(),
            php2rs_compatibility_tools::value::url::urldecode(pass.as_bytes()),
        ]
        .concat();
        let _ = write!(
            head,
            "Authorization: Basic {}\r\n",
            php2rs_compatibility_tools::value::base64::encode(&credentials)
        );
    }
    if !has_header(&headers, "host") {
        let _ = write!(head, "Host: {}\r\n", target.authority);
    }
    if !has_header(&headers, "connection") {
        head.push_str("Connection: close\r\n");
    }
    let has_body = !context.content.is_empty();
    if has_body && !has_header(&headers, "content-length") {
        let _ = write!(head, "Content-Length: {}\r\n", context.content.len());
    }
    let mut bytes = head.into_bytes();
    for h in &headers {
        bytes.extend_from_slice(h);
        bytes.extend_from_slice(b"\r\n");
    }
    if has_body && !has_header(&headers, "content-type") {
        bytes.extend_from_slice(b"Content-Type: application/x-www-form-urlencoded\r\n");
    }
    bytes.extend_from_slice(b"\r\n");
    bytes.extend_from_slice(&context.content);
    bytes
}

/// `CONNECT` through the proxy, for an HTTPS target.
fn tunnel(conn: &mut Conn, target: &Target, headers: &[Vec<u8>]) -> Result<(), String> {
    let mut request = format!(
        "CONNECT {}:{} HTTP/1.1\r\nHost: {}:{}\r\n",
        target.host, target.port, target.host, target.port
    )
    .into_bytes();
    for h in headers {
        if has_header(std::slice::from_ref(h), "proxy-authorization") {
            request.extend_from_slice(h);
            request.extend_from_slice(b"\r\n");
        }
    }
    request.extend_from_slice(b"\r\n");
    conn.write_all(&request).map_err(|e| reason(&e))?;
    // The proxy's answer, up to its empty line.
    let mut line = Vec::new();
    let mut first = true;
    loop {
        line.clear();
        read_line(conn, &mut line).map_err(|e| reason(&e))?;
        if line.is_empty() {
            return Err("Failed to connect through the proxy".to_owned());
        }
        if first {
            first = false;
            let ok = line
                .split(|b| *b == b' ')
                .nth(1)
                .is_some_and(|c| c.starts_with(b"2"));
            if !ok {
                return Err(format!(
                    "HTTP request failed! {}",
                    String::from_utf8_lossy(line.trim_ascii_end())
                ));
            }
        }
        if line == b"\r\n" || line == b"\n" {
            return Ok(());
        }
    }
}

/// One line, byte by byte so that nothing after it is consumed.
fn read_line(conn: &mut Conn, line: &mut Vec<u8>) -> io::Result<()> {
    let mut byte = [0];
    loop {
        match conn.read(&mut byte) {
            Ok(0) => return Ok(()),
            Ok(_) => {
                line.push(byte[0]);
                if byte[0] == b'\n' {
                    return Ok(());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Reads the head: the `wrapper_data` lines, body bytes read past it, and
/// whether the connection ended.
/// The head as read: its lines, the body bytes read with it, whether the
/// connection ended, and whether the timeout cut it.
type Head = (Vec<Vec<u8>>, Vec<u8>, bool, bool);

fn read_head(conn: &mut Conn, timeout: f64) -> Result<Head, String> {
    let deadline = duration(timeout).map(|t| Instant::now() + t);
    let mut buffer: Vec<u8> = Vec::new();
    let mut eof = false;
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut at = 0;
    let mut in_interim = false;
    // The wrapper skips one informational response at most.
    let mut skipped = false;
    loop {
        // Complete lines in the buffer.
        while let Some(nl) = buffer[at..].iter().position(|b| *b == b'\n') {
            let raw = buffer[at..at + nl].to_vec();
            at += nl + 1;
            let line = raw.trim_ascii_end().to_vec();
            if line.is_empty() {
                if in_interim {
                    in_interim = false;
                    continue;
                }
                if lines.is_empty() {
                    continue;
                }
                return Ok((lines, buffer[at..].to_vec(), eof, false));
            }
            if in_interim {
                continue;
            }
            if lines.is_empty() && !skipped && is_interim(&line) {
                skipped = true;
                in_interim = true;
                continue;
            }
            if (raw.first() == Some(&b' ') || raw.first() == Some(&b'\t')) && !lines.is_empty() {
                if let Some(last) = lines.last_mut() {
                    last.push(b' ');
                    last.extend_from_slice(raw.trim_ascii());
                }
                continue;
            }
            lines.push(line);
        }
        if eof {
            return Ok((lines, Vec::new(), true, false));
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Ok((lines, buffer[at..].to_vec(), false, true));
        }
        let mut chunk = [0; 4096];
        match conn.read(&mut chunk) {
            Ok(0) => eof = true,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                // The head did not arrive in time: the stream opens with
                // what was read.
                return Ok((lines, buffer[at..].to_vec(), false, true));
            }
            Err(e) if lines.is_empty() && buffer.is_empty() => return Err(reason(&e)),
            Err(_) => eof = true,
        }
    }
}

fn is_interim(line: &[u8]) -> bool {
    line.starts_with(b"HTTP/")
        && line
            .split(|b| *b == b' ')
            .nth(1)
            .is_some_and(|code| code.len() == 3 && code[0] == b'1' && code != b"101")
}

impl HttpStream {
    /// `while (false !== ($line = fgets($h)) && '' !== $line =
    /// rtrim($line, "\r\n"))` on the blocking stream: the lines of a head
    /// that follows the one the wrapper read.
    pub fn read_head_lines(&mut self) -> Vec<Vec<u8>> {
        let deadline = duration(self.timeout).map(|t| Instant::now() + t);
        let mut lines = Vec::new();
        loop {
            let end = self.pending.iter().position(|b| *b == b'\n');
            if end.is_none() && !self.eof {
                if deadline.is_some_and(|d| Instant::now() >= d) {
                    self.timed_out = true;
                    return lines;
                }
                let mut chunk = [0; 4096];
                match self.conn.read(&mut chunk) {
                    Ok(0) => self.eof = true,
                    Ok(n) => self.pending.extend_from_slice(&chunk[..n]),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) =>
                    {
                        self.timed_out = true;
                        return lines;
                    }
                    Err(_) => self.eof = true,
                }
                continue;
            }
            let end = end.map_or(self.pending.len(), |end| end + 1);
            let mut line: Vec<u8> = self.pending.drain(..end).collect();
            while line.pop_if(|b| matches!(*b, b'\r' | b'\n')).is_some() {}
            if line.is_empty() {
                return lines;
            }
            lines.push(line);
        }
    }

    /// `fread($h, $length)` on the non-blocking stream: what is there, up
    /// to `length` bytes, possibly nothing.
    ///
    /// # Errors
    ///
    /// The notification callback's error.
    pub fn read<E>(&mut self, length: usize, notify: Notify<'_, E>) -> Result<Vec<u8>, E> {
        let mut data = Vec::new();
        if !self.pending.is_empty() {
            let n = length.min(self.pending.len());
            data = self.pending.drain(..n).collect();
        } else if !self.eof {
            drop(self.conn.tcp().set_nonblocking(true));
            let mut buffer = vec![0; length.max(1)];
            // The byte that `closed()` took comes first.
            let taken = usize::from(self.peeked.is_some());
            if let Some(byte) = self.peeked.take() {
                buffer[0] = byte;
            }
            match self.conn.read(&mut buffer[taken..]) {
                Ok(n) => {
                    // Nothing is the end, unless `closed()` took a byte:
                    // then the next read finds the end.
                    self.eof = taken + n == 0;
                    buffer.truncate(taken + n);
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    buffer.truncate(taken);
                }
                // A reset or a TLS error ends the stream, as PHP's read
                // returns nothing more.
                Err(_) => {
                    self.eof = true;
                    buffer.truncate(taken);
                }
            }
            data = buffer;
        }
        if !data.is_empty() {
            self.dl_now += i64::try_from(data.len()).unwrap_or(i64::MAX);
            notify(Notification::Progress {
                dl_now: self.dl_now,
                dl_size: self.dl_size,
            })?;
        }
        Ok(data)
    }

    /// `stream_get_meta_data($h)['timed_out']`: the timeout cut the head.
    pub const fn timed_out(&self) -> bool {
        self.timed_out
    }

    /// Body bytes read with the head and not read yet (PHP's
    /// `unread_bytes`, in part).
    pub fn unread_bytes(&self) -> usize {
        self.pending.len()
    }

    /// `feof($h)`.
    pub fn eof(&self) -> bool {
        self.eof && self.pending.is_empty()
    }

    /// Whether a read would find something (data or the end): PHP's
    /// `stream_select()` on this stream.
    pub fn ready(&mut self) -> bool {
        if !self.pending.is_empty() || self.peeked.is_some() || self.eof {
            return true;
        }
        match &mut self.conn {
            Conn::Plain(tcp) => {
                drop(tcp.set_nonblocking(true));
                let mut byte = [0];
                match tcp.peek(&mut byte) {
                    Ok(_) => true,
                    Err(e) => e.kind() != io::ErrorKind::WouldBlock,
                }
            }
            // Decoded bytes, the end or an error: bytes that are not a
            // whole record yet are nothing to read.
            Conn::Tls(tls) => tls.is_ready(),
        }
    }

    /// Whether the peer has closed the connection and nothing is left to
    /// read, found without waiting: what PHP's `feof($h)` finds when the
    /// close came after the last read.
    pub fn closed(&mut self) -> bool {
        if self.eof || !self.pending.is_empty() || self.peeked.is_some() {
            return self.eof();
        }
        match &mut self.conn {
            Conn::Plain(tcp) => {
                drop(tcp.set_nonblocking(true));
                // No byte and no error is the peer's close.
                let mut byte = [0];
                self.eof = matches!(tcp.peek(&mut byte), Ok(0));
            }
            // With TLS the close is a record too, and only a read tells
            // it from the body: a byte of the body waits for the next
            // read.
            Conn::Tls(tls) => {
                if tls.is_ready() {
                    drop(tls.socket().set_nonblocking(true));
                    let mut byte = [0];
                    match tls.read(&mut byte) {
                        Ok(0) => self.eof = true,
                        Ok(_) => self.peeked = Some(byte[0]),
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                            ) => {}
                        // An end without TLS's closing message, a reset
                        // or a TLS error: nothing more comes.
                        Err(_) => self.eof = true,
                    }
                }
            }
        }
        self.eof
    }

    /// `fclose($h)`.
    pub fn close(&self) {
        drop(self.conn.tcp().shutdown(Shutdown::Both));
    }
}

/// Certificates in DER, leaf first.
type CertificateChain = Vec<Vec<u8>>;

/// Why a connection is not encrypted.
enum Refused {
    /// PHP's warnings, in its order.
    Warnings(Vec<String>),
    /// What PHP throws for an option.
    Thrown(Box<Thrown>),
    /// What PHP's OpenSSL does and rustls does not.
    Unsupported(String),
}

impl Refused {
    /// How `fopen(url)` fails: the warnings of TLS, then those of
    /// `fopen()`. After a proxy's tunnel PHP has one text for its two.
    fn failure<E>(self, url: &str, tunnelled: bool) -> Failure<E> {
        let error = match self {
            Self::Warnings(mut earlier) => {
                let reason = if tunnelled {
                    "Cannot connect to HTTPS server through proxy"
                } else {
                    earlier.push("fopen(): Failed to enable crypto".to_owned());
                    "operation failed"
                };
                OpenError::new(url, reason, earlier)
            }
            Self::Thrown(thrown) => return Failure::Thrown(thrown),
            Self::Unsupported(what) => {
                let reason = format!("{what} is not supported by this port");
                OpenError::new(url, &reason, Vec::new())
            }
        };
        Failure::Warning(error)
    }
}

/// The `ssl` options as a PHP context has them.
fn context_options(ssl: &SslOptions) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("verify_peer", Value::Bool(ssl.verify_peer));
    options.insert("verify_peer_name", Value::Bool(ssl.verify_peer_name));
    let paths = [
        ("cafile", &ssl.cafile),
        ("capath", &ssl.capath),
        ("local_cert", &ssl.local_cert),
        ("local_pk", &ssl.local_pk),
    ];
    for (name, path) in paths {
        if let Some(path) = path {
            options.insert(name, Value::string(path.to_string_lossy().into_owned()));
        }
    }
    if let Some(name) = &ssl.peer_name {
        options.insert("peer_name", Value::string(name.as_str()));
    }
    if !ssl.peer_fingerprint.is_empty() {
        let mut fingerprints = PhpArray::new();
        for (algorithm, digest) in &ssl.peer_fingerprint {
            fingerprints.insert(algorithm.as_str(), Value::string(digest.as_str()));
        }
        options.insert("peer_fingerprint", Value::Array(fingerprints));
    }
    options.insert("allow_self_signed", Value::Bool(ssl.allow_self_signed));
    if ssl.crypto_method != 0 {
        options.insert("crypto_method", Value::Int(ssl.crypto_method));
    }
    options.insert(
        "capture_peer_cert_chain",
        Value::Bool(ssl.capture_peer_cert_chain),
    );
    let mut context = PhpArray::new();
    context.insert("ssl", Value::Array(options));
    context
}

/// TLS over `tcp` as PHP sets it up with the `ssl` options: the handshake
/// and the checks of the certificate, of its name and of its fingerprint
/// are compatibility-tools' `enable_crypto()`. `host` is the name that the
/// certificate has to have when there is no `peer_name`.
fn encrypt(
    tcp: TcpStream,
    host: &str,
    ssl: &SslOptions,
    timeout: f64,
) -> Result<(Conn, Option<CertificateChain>), Refused> {
    let timeout = duration(timeout);
    let (encrypted, warnings) = error_handler::collect(|| {
        let context = stream_context_create(&context_options(ssl))?;
        let stream = enable_crypto(tcp, host.as_bytes(), &context, timeout, "fopen")?;
        Ok::<_, StreamError>((stream, context))
    });
    match encrypted {
        Ok((Some(stream), context)) if warnings.is_empty() => {
            // The handshake has left the socket without limits.
            drop(stream.socket().set_read_timeout(timeout));
            drop(stream.socket().set_write_timeout(timeout));
            Ok((Conn::Tls(Box::new(stream)), captured_chain(&context)))
        }
        Ok(_) => Err(Refused::Warnings(
            warnings
                .iter()
                .map(|warning| warning.message.to_string_lossy().into_owned())
                .collect(),
        )),
        Err(StreamError::Thrown(thrown)) => Err(Refused::Thrown(Box::new(thrown))),
        Err(StreamError::Unsupported(what)) => Err(Refused::Unsupported(what.0)),
    }
}

/// The certificates that `capture_peer_cert_chain` has put into the
/// context.
fn captured_chain(context: &Resource) -> Option<CertificateChain> {
    let options = stream_context_get_options(context).ok()?;
    let Some(Value::Array(ssl)) = options.get(&Key::from("ssl")) else {
        return None;
    };
    let Some(Value::Array(chain)) = ssl.get(&Key::from("peer_certificate_chain")) else {
        return None;
    };
    let der = |certificate: &Value| {
        let certificate: &OpenSslCertificate = certificate.as_object()?.downcast_ref()?;
        Some(certificate.der().to_vec())
    };
    Some(chain.values().filter_map(der).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_hosts_and_ports() {
        assert_eq!(Some(("a".to_owned(), 80)), split_host_port("a", 80));
        assert_eq!(Some(("a".to_owned(), 8080)), split_host_port("a:8080", 80));
        assert_eq!(
            Some(("::1".to_owned(), 8087)),
            split_host_port("[::1]:8087", 80)
        );
    }
}

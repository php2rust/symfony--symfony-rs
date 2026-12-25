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
//! HTTPS is TLS 1.2 or 1.3 through rustls (PHP's OpenSSL also offers older
//! versions; `crypto_method` only chooses between these two). The trusted
//! roots are `cafile` and `capath` when given, else the system's store, as
//! OpenSSL's default paths are. `ciphers` and `passphrase` are not
//! supported (an encrypted `local_pk` fails), and
//! `capture_peer_cert_chain` keeps the certificates as DER bytes.
//!
//! Upstream: none

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme,
    StreamOwned,
};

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
    /// `peer_fingerprint`: algorithm (`md5`, `sha1`, `sha256`) and the
    /// expected lower-case hex digest of the leaf certificate.
    pub peer_fingerprint: Vec<(String, String)>,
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

/// A failed `fopen()`: PHP's warning, and the notice it may have raised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenError {
    /// The warning's text.
    pub message: String,
}

/// The connection.
enum Conn {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Conn {
    fn tcp(&self) -> &TcpStream {
        match self {
            Self::Plain(s) => s,
            Self::Tls(s) => s.get_ref(),
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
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
    eof: bool,
    dl_now: i64,
    dl_size: i64,
    timed_out: bool,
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
    /// PHP's warning.
    Warning(OpenError),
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
    let fail = |reason: &str| {
        Failure::Warning(OpenError {
            message: format!("fopen({url}): Failed to open stream: {reason}"),
        })
    };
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
        Some((true, host, _)) => tls(tcp, host, &context.ssl, false).map_err(|r| fail(&r))?.0,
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
        let name = context
            .ssl
            .peer_name
            .clone()
            .unwrap_or_else(|| target.host.clone());
        let (tls_conn, peer) = tls(tcp, &name, &context.ssl, true).map_err(|r| fail(&r))?;
        conn = tls_conn;
        peer
    } else {
        None
    };

    let request = request_bytes(context, &target, proxy.is_some());
    if let Err(e) = conn.write_all(&request).and_then(|()| conn.flush()) {
        return Err(fail(&reason(&e)));
    }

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
        eof,
        dl_now: 0,
        dl_size,
        timed_out,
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
            php_value::url::urldecode(user.as_bytes()),
            b":".to_vec(),
            php_value::url::urldecode(pass.as_bytes()),
        ]
        .concat();
        let _ = write!(
            head,
            "Authorization: Basic {}\r\n",
            php_value::base64::encode(&credentials)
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
            if lines.is_empty() && is_interim(&line) {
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
            .is_some_and(|code| code.len() == 3 && code[0] == b'1')
}

impl HttpStream {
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
            match self.conn.read(&mut buffer) {
                Ok(0) => self.eof = true,
                Ok(n) => {
                    buffer.truncate(n);
                    data = buffer;
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                // A reset or a TLS error ends the stream, as PHP's read
                // returns nothing more.
                Err(_) => self.eof = true,
            }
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
        if !self.pending.is_empty() || self.eof {
            return true;
        }
        if let Conn::Tls(tls) = &mut self.conn
            && tls
                .conn
                .process_new_packets()
                .is_ok_and(|state| state.plaintext_bytes_to_read() > 0)
        {
            return true;
        }
        let tcp = self.conn.tcp();
        drop(tcp.set_nonblocking(true));
        let mut byte = [0];
        match tcp.peek(&mut byte) {
            Ok(_) => true,
            Err(e) => e.kind() != io::ErrorKind::WouldBlock,
        }
    }

    /// Whether the peer has closed the connection and nothing is left to
    /// read, found without waiting: what PHP's `feof($h)` finds when the
    /// close came after the last read.
    pub fn closed(&mut self) -> bool {
        if self.eof || !self.pending.is_empty() {
            return self.eof();
        }
        if let Conn::Tls(tls) = &mut self.conn
            && tls
                .conn
                .process_new_packets()
                .is_ok_and(|state| state.plaintext_bytes_to_read() > 0)
        {
            return false;
        }
        let tcp = self.conn.tcp();
        drop(tcp.set_nonblocking(true));
        // No byte and no error is the peer's close. Bytes are data or,
        // with TLS, a record that the next read decodes.
        let mut byte = [0];
        self.eof = matches!(tcp.peek(&mut byte), Ok(0));
        self.eof
    }

    /// `fclose($h)`.
    pub fn close(&self) {
        drop(self.conn.tcp().shutdown(Shutdown::Both));
    }
}

/// Certificates in DER, leaf first.
type CertificateChain = Vec<Vec<u8>>;

/// A TLS connection over `tcp`, checked as the `ssl` options say.
fn tls(
    tcp: TcpStream,
    name: &str,
    ssl: &SslOptions,
    check: bool,
) -> Result<(Conn, Option<CertificateChain>), String> {
    let config = client_config(ssl, check)?;
    let server_name = ServerName::try_from(name.to_owned())
        .map_err(|_| format!("Unable to set the TLS server name \"{name}\""))?;
    let connection = ClientConnection::new(Arc::new(config), server_name)
        .map_err(|e| format!("SSL operation failed: {e}"))?;
    let mut stream = StreamOwned::new(connection, tcp);
    while stream.conn.is_handshaking() {
        stream
            .conn
            .complete_io(&mut stream.sock)
            .map_err(|e| format!("SSL operation failed: {e}"))?;
    }
    let chain: Option<Vec<Vec<u8>>> = stream
        .conn
        .peer_certificates()
        .map(|certs| certs.iter().map(|c| c.as_ref().to_vec()).collect());
    if check && !ssl.peer_fingerprint.is_empty() {
        let leaf = chain
            .as_ref()
            .and_then(|c| c.first())
            .cloned()
            .unwrap_or_default();
        check_fingerprint(&leaf, &ssl.peer_fingerprint)?;
    }
    Ok((Conn::Tls(Box::new(stream)), chain))
}

fn check_fingerprint(leaf: &[u8], expected: &[(String, String)]) -> Result<(), String> {
    use md5::Md5;
    use sha1::Sha1;
    use sha2::{Digest, Sha256};
    for (algorithm, digest) in expected {
        let actual = match algorithm.as_str() {
            "md5" => hex(&Md5::digest(leaf)),
            "sha1" => hex(&Sha1::digest(leaf)),
            "sha256" => hex(&Sha256::digest(leaf)),
            _ => {
                return Err(
                    "Invalid peer_fingerprint array; md5, sha1 and sha256 are supported".to_owned(),
                );
            }
        };
        if !actual.eq_ignore_ascii_case(digest) {
            return Err("peer_fingerprint match failure".to_owned());
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[expect(
    deprecated,
    reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
)]
fn client_config(ssl: &SslOptions, check: bool) -> Result<ClientConfig, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    // TLS 1.3 alone when only its bit is set; else 1.2 and 1.3.
    let versions: &[&rustls::SupportedProtocolVersion] =
        if ssl.crypto_method != 0 && ssl.crypto_method & !0x41 == 0 {
            &[&rustls::version::TLS13]
        } else {
            rustls::DEFAULT_VERSIONS
        };
    let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_protocol_versions(versions)
        .map_err(|e| e.to_string())?;

    let verify = check && ssl.verify_peer;
    let builder = if verify {
        let roots = Arc::new(roots(ssl));
        let webpki = WebPkiServerVerifier::builder_with_provider(roots, Arc::clone(&provider))
            .build()
            .map_err(|e| e.to_string())?;
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Verifier {
                inner: Some(webpki),
                check_name: ssl.verify_peer_name,
                provider,
            }))
    } else {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Verifier {
                inner: None,
                check_name: false,
                provider,
            }))
    };

    match (&ssl.local_cert, check) {
        (Some(cert), true) => {
            let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert)
                .map_err(|_| format!("Unable to set local cert chain file `{}'", cert.display()))?
                .filter_map(Result::ok)
                .collect();
            let key_file = ssl.local_pk.as_ref().unwrap_or(cert);
            let key = PrivateKeyDer::from_pem_file(key_file)
                .map_err(|_| format!("Unable to set private key file `{}'", key_file.display()))?;
            builder
                .with_client_auth_cert(certs, key)
                .map_err(|e| e.to_string())
        }
        _ => Ok(builder.with_no_client_auth()),
    }
}

fn roots(ssl: &SslOptions) -> RootCertStore {
    let mut store = RootCertStore::empty();
    let mut files: Vec<PathBuf> = Vec::new();
    if let Some(cafile) = &ssl.cafile {
        files.push(cafile.clone());
    }
    if let Some(capath) = &ssl.capath
        && let Ok(entries) = std::fs::read_dir(capath)
    {
        files.extend(
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_file()),
        );
    }
    if files.is_empty() {
        for cert in rustls_native_certs::load_native_certs().certs {
            drop(store.add(cert));
        }
    } else {
        for file in files {
            let Ok(certs) = CertificateDer::pem_file_iter(&file) else {
                continue;
            };
            for cert in certs.filter_map(Result::ok) {
                drop(store.add(cert));
            }
        }
    }
    store
}

/// `verify_peer` and `verify_peer_name`.
#[derive(Debug)]
struct Verifier {
    inner: Option<Arc<WebPkiServerVerifier>>,
    check_name: bool,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl Verifier {
    /// The handshake signature, checked with the certificate's public key
    /// alone: with `verify_peer` off, OpenSSL takes any certificate (an
    /// X.509 v1 one too, which webpki refuses to parse) but still checks
    /// that the server holds its key.
    fn verify_with_key(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let bad = || rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding);
        let (algorithm, key) = subject_public_key(cert.as_ref()).ok_or_else(bad)?;
        let candidates = self
            .provider
            .signature_verification_algorithms
            .mapping
            .iter()
            .filter(|(scheme, _)| *scheme == dss.scheme)
            .flat_map(|(_, algorithms)| algorithms.iter());
        let mut error = rustls::Error::InvalidCertificate(
            rustls::CertificateError::UnsupportedSignatureAlgorithmForPublicKeyContext {
                signature_algorithm_id: Vec::new(),
                public_key_algorithm_id: algorithm.to_vec(),
            },
        );
        for candidate in candidates {
            if candidate.public_key_alg_id().as_ref() != algorithm {
                continue;
            }
            match candidate.verify_signature(key, message, dss.signature()) {
                Ok(()) => return Ok(HandshakeSignatureValid::assertion()),
                Err(_) => {
                    error =
                        rustls::Error::InvalidCertificate(rustls::CertificateError::BadSignature);
                }
            }
        }
        Err(error)
    }
}

/// One DER element: its tag, its contents and what follows it.
fn der_element(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > std::mem::size_of::<usize>() || rest.len() < count {
            return None;
        }
        let (bytes, rest) = rest.split_at(count);
        let length = bytes
            .iter()
            .fold(0_usize, |length, b| (length << 8) | usize::from(*b));
        (length, rest)
    };
    if rest.len() < length {
        return None;
    }
    let (contents, rest) = rest.split_at(length);
    Some((tag, contents, rest))
}

/// The contents of the certificate's `AlgorithmIdentifier` (without its
/// SEQUENCE header, as webpki compares them) and its public key bits.
fn subject_public_key(cert: &[u8]) -> Option<(&[u8], &[u8])> {
    const SEQUENCE: u8 = 0x30;
    let (SEQUENCE, certificate, _) = der_element(cert)? else {
        return None;
    };
    let (SEQUENCE, mut tbs, _) = der_element(certificate)? else {
        return None;
    };
    // [0] version, absent in a v1 certificate.
    if tbs.first() == Some(&0xa0) {
        tbs = der_element(tbs)?.2;
    }
    // serialNumber, signature, issuer, validity, subject.
    for _ in 0..5 {
        tbs = der_element(tbs)?.2;
    }
    let (SEQUENCE, spki, _) = der_element(tbs)? else {
        return None;
    };
    let (SEQUENCE, algorithm, rest) = der_element(spki)? else {
        return None;
    };
    let (0x03, bits, _) = der_element(rest)? else {
        return None;
    };
    // The bit string's count of unused bits is 0 for a key.
    let (0, key) = bits.split_first()? else {
        return None;
    };
    Some((algorithm, key))
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let Some(inner) = &self.inner else {
            return Ok(ServerCertVerified::assertion());
        };
        match inner.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now) {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::NotValidForName
                | rustls::CertificateError::NotValidForNameContext { .. },
            )) if !self.check_name => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        if self.inner.is_none() {
            return self.verify_with_key(message, cert, dss);
        }
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        if self.inner.is_none() {
            return self.verify_with_key(message, cert, dss);
        }
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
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

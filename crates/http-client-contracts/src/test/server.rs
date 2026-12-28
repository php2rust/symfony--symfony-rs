//! The CLI web server of `php -S`, as the test server needs it: one
//! request per connection, scripts run one at a time, and the answer PHP
//! writes for a script's `header()`, `http_response_code()`, `echo`,
//! `flush()` and `ob_start('ob_gzhandler')` calls.
//!
//! Written from PHP 8.4.27's answers to 66 raw requests and to every status
//! code from 100 to 599 (`tests/data/test_server.json`, recorded by
//! `scripts/record.sh http-client-test-server` from
//! `oracle/recorders/http_client_test_server.php`); no PHP source code is
//! used (PLAN.md decision 8). What the recordings show, and this server
//! does:
//!
//! - The status line has the request's protocol and the reason phrase of
//!   [`reason_phrase`] (or the one of a `header('HTTP/1.1 ...')` line).
//!   Then come `Host` (the request's, when it sent one),
//!   `Date`, `Connection: close`, `X-Powered-By: PHP/8.4.27`, the script's
//!   headers in order, and `Content-type: text/html; charset=UTF-8` when
//!   the script set no content type (not for a 304 sent without a body).
//! - A `text/*` content type without a charset is sent as
//!   `Content-type: <type>;charset=UTF-8`.
//! - Output goes out as the script writes it, after the headers; there is
//!   no `Content-Length` unless the script sets one, and the connection is
//!   closed at the end. A HEAD answer has no body.
//! - `$_SERVER` holds `SERVER_PROTOCOL`, `SERVER_NAME` (the listen
//!   address), `REQUEST_URI` (the request target as sent),
//!   `REQUEST_METHOD`, `PHP_AUTH_USER` and `PHP_AUTH_PW` (a `Basic`
//!   authorization with a colon), `REMOTE_ADDR`, `REMOTE_PORT`, then one
//!   `HTTP_*` entry per header name in order (`Content-Type` and
//!   `Content-Length` included), values of repeated headers joined by
//!   `, `.
//! - `$_POST` is filled only for a POST with a form or multipart body (a
//!   chunked body is decoded first).
//! - `ob_gzhandler` compresses with gzip when `Accept-Encoding` names gzip,
//!   else with deflate (zlib format) when it names deflate; it adds
//!   `Content-Encoding` (when it compresses) and `Vary: Accept-Encoding`
//!   when it first runs, before the headers are sent.
//!
//! Upstream: none

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use flate2::Compression;
use flate2::write::{GzEncoder, ZlibEncoder};
use php2rs_compatibility_tools::value::vars::{Duplicate, register};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// A router script: answers one request.
pub type Router = fn(&Request, &mut Output) -> io::Result<()>;

/// The longest request head read, as a guard.
const MAX_HEAD: usize = 64 * 1024;

/// A running server.
pub struct Server {
    stop: Arc<AtomicBool>,
    address: SocketAddr,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// Listens on `address`; `server_name` is `$_SERVER['SERVER_NAME']`.
    ///
    /// # Errors
    ///
    /// When the address cannot be bound.
    pub fn start(address: SocketAddr, server_name: &str, router: Router) -> io::Result<Self> {
        let listener = bind(address)?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = Arc::clone(&stop);
            let server_name = server_name.to_owned();
            thread::Builder::new()
                .name(format!("test-http-server-{}", address.port()))
                .spawn(move || serve(&listener, &stop, &server_name, router))?
        };
        Ok(Self {
            stop,
            address,
            thread: Some(thread),
        })
    }

    /// Stops the server and waits for its thread.
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the accept() call up.
        drop(TcpStream::connect_timeout(
            &self.address,
            Duration::from_secs(1),
        ));
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

/// Binds, retrying for a while: a server that just stopped may still hold
/// the port.
fn bind(address: SocketAddr) -> io::Result<TcpListener> {
    let mut tries = 0;
    loop {
        match TcpListener::bind(address) {
            Ok(listener) => return Ok(listener),
            Err(e) if tries < 40 => {
                tries += 1;
                drop(e);
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e),
        }
    }
}

fn serve(listener: &TcpListener, stop: &AtomicBool, server_name: &str, router: Router) {
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else {
            continue;
        };
        // Errors are the client's: the next connection is served.
        drop(handle(stream, stop, server_name, router));
    }
}

fn handle(
    stream: TcpStream,
    stop: &AtomicBool,
    server_name: &str,
    router: Router,
) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let remote = stream.peer_addr()?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let Some(request) = Request::read(&mut reader, remote, server_name)? else {
        return Ok(());
    };
    let mut output = Output::new(stream, &request, stop);
    let result = router(&request, &mut output);
    let end = output.end();
    result.and(end)
}

/// One request, and the superglobals PHP builds from it.
#[derive(Debug, Clone)]
pub struct Request {
    method: String,
    target: Vec<u8>,
    protocol: String,
    headers: Vec<(Vec<u8>, Vec<u8>)>,
    body: Vec<u8>,
    server: PhpArray,
    get: PhpArray,
    post: PhpArray,
}

impl Request {
    /// Reads a request; `None` when the client sent nothing.
    fn read(
        reader: &mut BufReader<TcpStream>,
        remote: SocketAddr,
        server_name: &str,
    ) -> io::Result<Option<Self>> {
        let mut lines: Vec<Vec<u8>> = Vec::new();
        let mut size = 0;
        loop {
            let mut line = Vec::new();
            if reader.read_until(b'\n', &mut line)? == 0 {
                if lines.is_empty() {
                    return Ok(None);
                }
                break;
            }
            size += line.len();
            if size > MAX_HEAD {
                return Err(io::Error::other("request head too large"));
            }
            while line.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
                line.pop();
            }
            if line.is_empty() {
                if lines.is_empty() {
                    continue;
                }
                break;
            }
            lines.push(line);
        }

        let first = lines.remove(0);
        let mut parts = first.splitn(3, |b| *b == b' ');
        let method = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
        let target = parts.next().unwrap_or_default().to_vec();
        let protocol = String::from_utf8_lossy(parts.next().unwrap_or(b"HTTP/1.0")).into_owned();

        let headers: Vec<(Vec<u8>, Vec<u8>)> = lines
            .iter()
            .filter_map(|line| {
                let colon = line.iter().position(|b| *b == b':')?;
                let value = &line[colon + 1..];
                let start = value
                    .iter()
                    .position(|b| *b != b' ' && *b != b'\t')
                    .unwrap_or(value.len());
                Some((line[..colon].to_vec(), value[start..].to_vec()))
            })
            .collect();

        let header = |name: &str| {
            headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name.as_bytes()))
                .map(|(_, v)| v.clone())
        };
        let body =
            if header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case(b"chunked")) {
                read_chunked(reader)?
            } else {
                let length = header("content-length")
                    .and_then(|v| String::from_utf8(v).ok())
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                let mut body = vec![0; length];
                reader.read_exact(&mut body)?;
                body
            };

        let mut request = Self {
            method,
            target,
            protocol,
            headers,
            body,
            server: PhpArray::new(),
            get: PhpArray::new(),
            post: PhpArray::new(),
        };
        request.server = request.server_vars(remote, server_name);
        let query = request
            .target
            .iter()
            .position(|b| *b == b'?')
            .map_or(&[][..], |q| &request.target[q + 1..]);
        request.get = php2rs_compatibility_tools::value::vars::parse_str(query);
        request.post = request.post_vars();
        Ok(Some(request))
    }

    fn server_vars(&self, remote: SocketAddr, server_name: &str) -> PhpArray {
        let mut server = PhpArray::new();
        server.insert("SERVER_PROTOCOL", Value::from(self.protocol.as_str()));
        server.insert("SERVER_NAME", Value::from(server_name));
        server.insert(
            "REQUEST_URI",
            Value::String(PhpString::from(self.target.as_slice())),
        );
        server.insert("REQUEST_METHOD", Value::from(self.method.as_str()));
        if let Some((user, password)) = self.basic_auth() {
            server.insert("PHP_AUTH_USER", Value::String(user.into()));
            if !password.is_empty() {
                server.insert("PHP_AUTH_PW", Value::String(password.into()));
            }
        }
        server.insert("REMOTE_ADDR", Value::from(remote.ip().to_string()));
        server.insert("REMOTE_PORT", Value::from(remote.port().to_string()));
        for (name, value) in &self.headers {
            let mut key = b"HTTP_".to_vec();
            key.extend(name.iter().map(|b| {
                if *b == b'-' {
                    b'_'
                } else {
                    b.to_ascii_uppercase()
                }
            }));
            let key = Key::from_bytes(&key);
            let value = match server.get(&key).and_then(Value::as_string) {
                Some(previous) => [previous.as_bytes(), b", ", value].concat(),
                None => value.clone(),
            };
            server.insert(key, Value::String(value.into()));
        }
        server
    }

    fn basic_auth(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        let value = self.header("authorization")?;
        let encoded = value.strip_prefix(b"Basic ")?;
        let decoded = php2rs_compatibility_tools::value::base64::decode(encoded);
        let colon = decoded.iter().position(|b| *b == b':')?;
        Some((decoded[..colon].to_vec(), decoded[colon + 1..].to_vec()))
    }

    fn post_vars(&self) -> PhpArray {
        let mut post = PhpArray::new();
        if self.method != "POST" {
            return post;
        }
        let Some(content_type) = self.header("content-type") else {
            return post;
        };
        let lower = content_type.to_ascii_lowercase();
        if lower.starts_with(b"application/x-www-form-urlencoded") {
            return php2rs_compatibility_tools::value::vars::parse_str(&self.body);
        }
        if lower.starts_with(b"multipart/form-data") {
            let parsed = symfony_http_foundation::multipart::parse(&content_type, &self.body);
            for (name, value) in parsed.fields {
                register(&mut post, &name, value.into(), Duplicate::Replace);
            }
        }
        post
    }

    /// The first value of a header, by name in any case.
    pub fn header(&self, name: &str) -> Option<Vec<u8>> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name.as_bytes()))
            .map(|(_, v)| v.clone())
    }

    /// `$_SERVER`.
    pub const fn server(&self) -> &PhpArray {
        &self.server
    }

    /// `$_GET`.
    pub const fn get(&self) -> &PhpArray {
        &self.get
    }

    /// `$_POST`.
    pub const fn post(&self) -> &PhpArray {
        &self.post
    }

    /// `file_get_contents('php://input')`.
    pub fn input(&self) -> &[u8] {
        &self.body
    }

    /// `REQUEST_METHOD`.
    pub fn method(&self) -> &str {
        &self.method
    }

    /// `REQUEST_URI`.
    pub fn target(&self) -> &[u8] {
        &self.target
    }
}

fn read_chunked(reader: &mut BufReader<TcpStream>) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut line = Vec::new();
        reader.read_until(b'\n', &mut line)?;
        let size = String::from_utf8_lossy(&line);
        let size = size.trim().split(';').next().unwrap_or_default();
        let size =
            usize::from_str_radix(size, 16).map_err(|_| io::Error::other("bad chunk size"))?;
        if size == 0 {
            // Trailers, up to the empty line.
            loop {
                line.clear();
                if reader.read_until(b'\n', &mut line)? == 0 || line == b"\r\n" || line == b"\n" {
                    return Ok(body);
                }
            }
        }
        let start = body.len();
        body.resize(start + size, 0);
        reader.read_exact(&mut body[start..])?;
        line.clear();
        reader.read_until(b'\n', &mut line)?;
    }
}

/// The compressor of `ob_start('ob_gzhandler')`.
enum Gz {
    Gzip(GzEncoder<Vec<u8>>),
    Deflate(ZlibEncoder<Vec<u8>>),
    Plain(Vec<u8>),
}

impl Gz {
    fn write(&mut self, data: &[u8]) -> io::Result<()> {
        match self {
            Self::Gzip(e) => e.write_all(data),
            Self::Deflate(e) => e.write_all(data),
            Self::Plain(buffer) => {
                buffer.extend_from_slice(data);
                Ok(())
            }
        }
    }

    /// What is ready to send: a sync flush, or everything at the end.
    fn take(&mut self, end: bool) -> io::Result<Vec<u8>> {
        match self {
            Self::Gzip(e) => {
                if end {
                    e.try_finish()?;
                } else {
                    e.flush()?;
                }
                Ok(std::mem::take(e.get_mut()))
            }
            Self::Deflate(e) => {
                if end {
                    e.try_finish()?;
                } else {
                    e.flush()?;
                }
                Ok(std::mem::take(e.get_mut()))
            }
            Self::Plain(buffer) => Ok(std::mem::take(buffer)),
        }
    }
}

/// What the script sends: status, headers, output.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the SAPI's flags: HEAD request, headers sent, handler started"
)]
pub struct Output<'a> {
    stream: TcpStream,
    stop: &'a AtomicBool,
    protocol: String,
    host: Option<Vec<u8>>,
    head: bool,
    accept_encoding: Vec<u8>,
    status: i64,
    reason: Option<Vec<u8>>,
    headers: Vec<Vec<u8>>,
    headers_sent: bool,
    gz: Option<Gz>,
    gz_started: bool,
}

impl<'a> Output<'a> {
    fn new(stream: TcpStream, request: &Request, stop: &'a AtomicBool) -> Self {
        Self {
            stream,
            stop,
            protocol: request.protocol.clone(),
            host: request.header("host"),
            head: request.method == "HEAD",
            accept_encoding: request
                .header("accept-encoding")
                .unwrap_or_default()
                .to_ascii_lowercase(),
            status: 200,
            reason: None,
            headers: Vec::new(),
            headers_sent: false,
            gz: None,
            gz_started: false,
        }
    }

    /// The server is stopping: a script that never ends should return.
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// `header($line, $replace, $responseCode)`; `response_code` 0 keeps
    /// the status. Ignored once the headers are sent (PHP warns; the
    /// router writes the warning).
    pub fn header(&mut self, line: &[u8], replace: bool, response_code: i64) {
        if self.headers_sent {
            return;
        }
        if line.len() >= 5 && line[..5].eq_ignore_ascii_case(b"HTTP/") {
            let mut parts = line.splitn(3, |b| *b == b' ');
            parts.next();
            if let Some(code) = parts
                .next()
                .and_then(|c| std::str::from_utf8(c).ok())
                .and_then(|c| c.parse::<i64>().ok())
            {
                self.status = code;
                self.reason = parts.next().map(<[u8]>::to_vec);
            }
            return;
        }
        let Some(colon) = line.iter().position(|b| *b == b':') else {
            return;
        };
        let name = line[..colon].to_vec();
        if replace {
            self.headers.retain(|h| {
                let other = h.split(|b| *b == b':').next().unwrap_or_default();
                !other.eq_ignore_ascii_case(&name)
            });
        }
        self.headers.push(line.to_vec());
        if response_code > 0 {
            self.status = response_code;
            self.reason = None;
        } else if name.eq_ignore_ascii_case(b"location")
            && self.status != 201
            && !(300..400).contains(&self.status)
        {
            self.status = 302;
        }
    }

    /// `http_response_code($code)`.
    pub fn http_response_code(&mut self, code: i64) {
        if !self.headers_sent {
            self.status = code;
            self.reason = None;
        }
    }

    /// `headers_sent()`.
    pub const fn headers_sent(&self) -> bool {
        self.headers_sent
    }

    /// `ob_start('ob_gzhandler')`.
    pub fn ob_gzhandler(&mut self) {
        let accept = &self.accept_encoding;
        let contains = |word: &[u8]| accept.windows(word.len()).any(|w| w == word);
        self.gz = Some(if contains(b"gzip") {
            Gz::Gzip(GzEncoder::new(Vec::new(), Compression::default()))
        } else if contains(b"deflate") {
            Gz::Deflate(ZlibEncoder::new(Vec::new(), Compression::default()))
        } else {
            Gz::Plain(Vec::new())
        });
    }

    /// `echo $data`.
    ///
    /// # Errors
    ///
    /// When the client is gone.
    pub fn echo(&mut self, data: &[u8]) -> io::Result<()> {
        if let Some(gz) = &mut self.gz {
            return gz.write(data);
        }
        self.send(data)
    }

    /// `@ob_flush(); flush();`: what the output handler holds goes out,
    /// headers first.
    ///
    /// # Errors
    ///
    /// When the client is gone.
    pub fn flush(&mut self) -> io::Result<()> {
        if self.gz.is_some() {
            self.gz_headers();
            let data = self
                .gz
                .as_mut()
                .map_or(Ok(Vec::new()), |gz| gz.take(false))?;
            return self.send(&data);
        }
        self.send(b"")
    }

    /// The handler's headers, the first time it runs.
    fn gz_headers(&mut self) {
        if self.gz_started || self.headers_sent {
            return;
        }
        self.gz_started = true;
        match self.gz {
            Some(Gz::Gzip(_)) => self.headers.push(b"Content-Encoding: gzip".to_vec()),
            Some(Gz::Deflate(_)) => self.headers.push(b"Content-Encoding: deflate".to_vec()),
            _ => {}
        }
        self.headers.push(b"Vary: Accept-Encoding".to_vec());
    }

    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        if !self.headers_sent {
            let head = self.head_bytes(data.is_empty());
            self.headers_sent = true;
            self.stream.write_all(&head)?;
        }
        if !data.is_empty() && !self.head {
            self.stream.write_all(data)?;
        }
        self.stream.flush()
    }

    fn head_bytes(&self, no_body: bool) -> Vec<u8> {
        let mut head = format!("{} {} ", self.protocol, self.status).into_bytes();
        match &self.reason {
            Some(reason) => head.extend_from_slice(reason),
            None => head.extend_from_slice(reason_phrase(self.status).as_bytes()),
        }
        head.extend_from_slice(b"\r\n");
        if let Some(host) = &self.host {
            head.extend_from_slice(b"Host: ");
            head.extend_from_slice(host);
            head.extend_from_slice(b"\r\n");
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
        head.extend_from_slice(
            format!(
                "Date: {} GMT\r\nConnection: close\r\nX-Powered-By: PHP/8.4.27\r\n",
                php2rs_compatibility_tools::value::datetime::gmdate("D, d M Y H:i:s", now)
            )
            .as_bytes(),
        );
        let mut has_content_type = false;
        for line in &self.headers {
            if line.len() >= 13 && line[..13].eq_ignore_ascii_case(b"content-type:") {
                has_content_type = true;
                let value = line[13..].trim_ascii_start();
                let lower = value.to_ascii_lowercase();
                if lower.starts_with(b"text/") && !lower.windows(7).any(|w| w == b"charset") {
                    head.extend_from_slice(b"Content-type: ");
                    head.extend_from_slice(value);
                    head.extend_from_slice(b";charset=UTF-8\r\n");
                    continue;
                }
            }
            head.extend_from_slice(line);
            head.extend_from_slice(b"\r\n");
        }
        if !has_content_type && (!no_body || self.status != 304) {
            head.extend_from_slice(b"Content-type: text/html; charset=UTF-8\r\n");
        }
        head.extend_from_slice(b"\r\n");
        head
    }

    /// The end of the script: what is left goes out, then the connection
    /// closes.
    fn end(&mut self) -> io::Result<()> {
        if self.gz.is_some() {
            self.gz_headers();
            let data = self
                .gz
                .as_mut()
                .map_or(Ok(Vec::new()), |gz| gz.take(true))?;
            self.gz = None;
            self.send(&data)?;
        } else {
            self.send(b"")?;
        }
        self.stream.shutdown(Shutdown::Write)
    }
}

/// The reason phrase `php -S` writes for a status code.
pub const fn reason_phrase(code: i64) -> &'static str {
    match code {
        100 => "Continue",
        101 => "Switching Protocols",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        203 => "Non-Authoritative Information",
        204 => "No Content",
        205 => "Reset Content",
        206 => "Partial Content",
        300 => "Multiple Choices",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        305 => "Use Proxy",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        406 => "Not Acceptable",
        407 => "Proxy Authentication Required",
        408 => "Request Timeout",
        409 => "Conflict",
        410 => "Gone",
        411 => "Length Required",
        412 => "Precondition Failed",
        413 => "Request Entity Too Large",
        414 => "Request-URI Too Long",
        415 => "Unsupported Media Type",
        416 => "Requested Range Not Satisfiable",
        417 => "Expectation Failed",
        426 => "Upgrade Required",
        428 => "Precondition Required",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        451 => "Unavailable For Legal Reasons",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        505 => "HTTP Version Not Supported",
        506 => "Variant Also Negotiates",
        511 => "Network Authentication Required",
        _ => "Unknown Status Code",
    }
}

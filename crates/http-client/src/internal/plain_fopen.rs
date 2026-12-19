//! PHP's `http://` and `https://` stream wrapper as plain code opens it:
//! `fopen($url, 'r')` with no context, then blocking reads. Registered
//! with php-value's `fopen()` by [`register()`]; the stream is a
//! php-value resource ([`php_value::stream::CustomStream`]).
//!
//! Written from PHP 8.4.27's answers (`tests/data/plain_fopen.json`,
//! recorded by `scripts/record.sh http-client-plain-fopen` from
//! `oracle/recorders/http_client_plain_fopen.php`); no PHP source code is
//! used (PLAN.md decision 8). The request goes through this crate's
//! wrapper ([`super::http_wrapper`]) with PHP's defaults (HTTP/1.1,
//! `GET`, `Connection: close`, `default_socket_timeout` 60 s). What the
//! recordings show, and this stream does:
//!
//! - A `3xx` answer with a `Location` is followed (up to 20 times); its
//!   head lines stay in `wrapper_data` before the next answer's.
//! - A `4xx` or `5xx` answer fails: `fopen(<url>): Failed to open stream:
//!   HTTP request failed! <status line>\r\n`.
//! - A chunked body is decoded, and its `Transfer-Encoding` line leaves
//!   `wrapper_data`; a gzip body stays compressed.
//! - `stream_get_meta_data()`: `timed_out`, `blocked`, `eof`,
//!   `wrapper_data`, `wrapper_type` `http`, `stream_type`
//!   `tcp_socket/ssl` (also for `http://`), `mode`, `unread_bytes` (the
//!   body bytes read with the head and not read yet), `seekable` false,
//!   `uri`.
//! - A read takes what is there and, when that is less than asked, reads
//!   on once without waiting: a closed connection then ends the stream
//!   with that read (`feof()` true at once), as PHP does.
//! - `fseek()` fails with `fseek(): Stream does not support seeking`;
//!   `ftell()` counts the bytes read; `fstat()` is false (the stream is
//!   not seekable, which [`crate::http_client_trait`] reads); `fwrite()`
//!   answers the length (PHP writes to the socket; here nothing is sent).
//!
//! Refused (`Unsupported`): modes other than `r` and `rb`, a `Location`
//! that is neither an absolute URL nor an absolute path, more than 20
//! redirections.
//!
//! Upstream: none

use std::thread;
use std::time::{Duration, Instant};

use php_value::dateparse::Unsupported;
use php_value::stream::{self, CustomStream, Resource};
use php_value::{PhpArray, Thrown, Value};

use super::dechunker::Dechunker;
use super::http_wrapper::{self, Failure, HttpContext, HttpStream, Notification};

/// PHP's `default_socket_timeout`.
const TIMEOUT: f64 = 60.0;

/// PHP's `max_redirects`.
const MAX_REDIRECTS: usize = 20;

/// Makes php-value's `fopen()` open `http://` and `https://` URLs.
pub fn register() {
    stream::register_url_opener("http", open);
    stream::register_url_opener("https", open);
}

/// `fopen($url, $mode)`.
///
/// # Errors
///
/// What this stream does not do (see the module).
pub fn open(url: &[u8], mode: &[u8]) -> Result<Option<Resource>, Unsupported> {
    let unsupported =
        |what: &str| Unsupported(format!("fopen({}): {what}", String::from_utf8_lossy(url)));
    if !matches!(mode, b"r" | b"rb") {
        return Err(unsupported("only modes r and rb are supported"));
    }
    let Ok(original) = std::str::from_utf8(url) else {
        return Err(unsupported("the URL is not UTF-8"));
    };
    let context = HttpContext {
        protocol_version: "1.1".to_owned(),
        method: "GET".to_owned(),
        timeout: TIMEOUT,
        ..HttpContext::default()
    };

    let mut target = original.to_owned();
    let mut wrapper_data: Vec<Vec<u8>> = Vec::new();
    for _ in 0..=MAX_REDIRECTS {
        let mut notify = |_: Notification| Ok::<(), ()>(());
        let stream = match http_wrapper::open(&target, &context, &mut notify) {
            Ok(stream) => stream,
            Err(Failure::Warning(e)) => {
                stream::warn_custom(e.message);
                return Ok(None);
            }
            Err(Failure::Callback(())) => return Ok(None),
        };
        let status_line = stream.wrapper_data.first().cloned().unwrap_or_default();
        let status = status_code(&status_line);
        let location = header(&stream.wrapper_data, b"location");
        let chunked = header(&stream.wrapper_data, b"transfer-encoding")
            .is_some_and(|v| v.eq_ignore_ascii_case(b"chunked"));
        wrapper_data.extend(
            stream
                .wrapper_data
                .iter()
                .filter(|line| !(chunked && starts_with_ignore_case(line, b"transfer-encoding:")))
                .cloned(),
        );

        if (300..400).contains(&status)
            && let Some(location) = location
        {
            stream.close();
            target = resolve(&target, &location)
                .ok_or_else(|| unsupported("a Location that is not an absolute URL or path"))?;
            continue;
        }
        if 400 <= status {
            stream.close();
            let mut message =
                format!("fopen({original}): Failed to open stream: HTTP request failed! ");
            message.push_str(&String::from_utf8_lossy(&status_line));
            message.push_str("\r\n");
            stream::warn_custom(message);
            return Ok(None);
        }

        return Ok(Some(Resource::custom(PlainHttpStream {
            stream,
            wrapper_data,
            uri: original.to_owned(),
            mode: String::from_utf8_lossy(mode).into_owned(),
            dechunker: chunked.then(Dechunker::new),
            decoded: Vec::new(),
            position: 0,
            ended: false,
        })));
    }
    Err(unsupported("more than 20 redirections"))
}

/// The status code of a status line (`HTTP/1.1 200 OK`).
fn status_code(line: &[u8]) -> u16 {
    line.split(|&b| b == b' ')
        .nth(1)
        .and_then(|code| std::str::from_utf8(code).ok())
        .and_then(|code| code.parse().ok())
        .unwrap_or(0)
}

fn starts_with_ignore_case(line: &[u8], prefix: &[u8]) -> bool {
    line.len() >= prefix.len() && line[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// The value of the last `name` header line of the last answer.
fn header(lines: &[Vec<u8>], name: &[u8]) -> Option<Vec<u8>> {
    lines.iter().rev().find_map(|line| {
        let colon = line.iter().position(|&b| b == b':')?;
        line[..colon]
            .eq_ignore_ascii_case(name)
            .then(|| line[colon + 1..].trim_ascii().to_vec())
    })
}

/// `location` against `base`: an absolute URL, or an absolute path on
/// `base`'s scheme and authority.
fn resolve(base: &str, location: &[u8]) -> Option<String> {
    let location = std::str::from_utf8(location).ok()?;
    let lower = location.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(location.to_owned());
    }
    if !location.starts_with('/') || location.starts_with("//") {
        return None;
    }
    let scheme_end = base.find("://")? + 3;
    let authority_end = base[scheme_end..]
        .find(['/', '?', '#'])
        .map_or(base.len(), |at| scheme_end + at);
    Some(format!("{}{location}", &base[..authority_end]))
}

/// An open `fopen($url, 'r')` stream.
struct PlainHttpStream {
    stream: HttpStream,
    wrapper_data: Vec<Vec<u8>>,
    uri: String,
    mode: String,
    /// The decoder of a chunked body.
    dechunker: Option<Dechunker>,
    /// Decoded bytes not read yet.
    decoded: Vec<u8>,
    position: i64,
    /// A read found the connection closed.
    ended: bool,
}

impl PlainHttpStream {
    /// Bytes from the connection, waiting for them: empty at the end.
    fn receive(&mut self, length: usize) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_secs_f64(TIMEOUT);
        let mut notify = |_: Notification| Ok::<(), ()>(());
        loop {
            let data = self.stream.read(length, &mut notify).unwrap_or_default();
            if !data.is_empty() || self.stream.eof() || deadline <= Instant::now() {
                return data;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// The body's next bytes, decoded as PHP's dechunk filter does,
    /// waiting for them: empty at the end.
    fn body(&mut self, length: usize) -> Vec<u8> {
        if self.dechunker.is_none() {
            return self.receive(length);
        }
        while self.decoded.is_empty()
            && !self.dechunker.as_ref().is_some_and(Dechunker::is_finished)
        {
            let data = self.receive(length.max(8192));
            let Some(dechunker) = self.dechunker.as_mut() else {
                break;
            };
            match dechunker.dechunk(&data) {
                Ok(decoded) => self.decoded.extend_from_slice(&decoded),
                Err(_) => break,
            }
            if data.is_empty() {
                break;
            }
        }
        let n = length.min(self.decoded.len());
        self.decoded.drain(..n).collect()
    }

    /// PHP's end flag: set by a read that found the connection closed
    /// (not by the read that took the last bytes), or, for a chunked
    /// body, once the last chunk is decoded and read.
    fn at_end(&self) -> bool {
        match &self.dechunker {
            Some(dechunker) => self.decoded.is_empty() && (dechunker.is_finished() || self.ended),
            None => self.ended,
        }
    }
}

impl CustomStream for PlainHttpStream {
    fn read(&mut self, length: usize) -> Result<Option<Vec<u8>>, Thrown> {
        let mut data = self.body(length);
        if data.is_empty() {
            self.ended = true;
        } else if data.len() < length && self.dechunker.is_none() && self.stream.ready() {
            // PHP reads on while the connection has more at once: a
            // closed connection ends the stream with this read.
            let mut notify = |_: Notification| Ok::<(), ()>(());
            let more = self
                .stream
                .read(length - data.len(), &mut notify)
                .unwrap_or_default();
            if more.is_empty() && self.stream.eof() {
                self.ended = true;
            }
            data.extend_from_slice(&more);
        }
        self.position += i64::try_from(data.len()).unwrap_or(i64::MAX);
        Ok(Some(data))
    }

    fn write(&mut self, data: &[u8]) -> Result<Option<i64>, Thrown> {
        Ok(Some(i64::try_from(data.len()).unwrap_or(i64::MAX)))
    }

    fn eof(&mut self) -> Result<bool, Thrown> {
        Ok(self.at_end())
    }

    fn tell(&mut self) -> Option<i64> {
        Some(self.position)
    }

    fn seek(&mut self, _offset: i64, _whence: i64) -> Result<i64, Thrown> {
        stream::warn_custom("fseek(): Stream does not support seeking".to_owned());
        Ok(-1)
    }

    fn contents(&mut self, length: Option<usize>) -> Result<Option<Vec<u8>>, Thrown> {
        let mut out = Vec::new();
        while !self.at_end() && length.is_none_or(|l| out.len() < l) {
            let want = length.map_or(8192, |l| (l - out.len()).min(8192));
            let Some(data) = self.read(want)? else { break };
            out.extend_from_slice(&data);
        }
        Ok(Some(out))
    }

    fn meta_data(&mut self) -> PhpArray {
        let mut meta = PhpArray::new();
        meta.insert("timed_out", self.stream.timed_out().into());
        meta.insert("blocked", true.into());
        meta.insert("eof", self.at_end().into());
        let mut lines = PhpArray::new();
        for (i, line) in (0_i64..).zip(&self.wrapper_data) {
            lines.insert(i, Value::String(line.clone().into()));
        }
        meta.insert("wrapper_data", Value::Array(lines));
        meta.insert("wrapper_type", "http".into());
        meta.insert("stream_type", "tcp_socket/ssl".into());
        meta.insert("mode", self.mode.as_str().into());
        let unread = self.stream.unread_bytes() + self.decoded.len();
        meta.insert(
            "unread_bytes",
            i64::try_from(unread).unwrap_or(i64::MAX).into(),
        );
        meta.insert("seekable", false.into());
        meta.insert("uri", self.uri.as_str().into());
        meta
    }

    fn flush(&mut self) -> Result<bool, Thrown> {
        // No write is buffered.
        Ok(true)
    }

    fn stat(&mut self) -> Result<Option<PhpArray>, Thrown> {
        // The http:// wrapper stats nothing.
        Ok(None)
    }

    fn close(&mut self) {
        self.stream.close();
    }
}

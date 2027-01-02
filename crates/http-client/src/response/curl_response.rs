//! Port of Symfony\Component\HttpClient\Response\CurlResponse.php: the
//! response of `CurlHttpClient`, transferred by libcurl.
//!
//! PHP sets closures as curl callbacks; here they are the methods of
//! [`CurlHandler`], the handler of the easy handle, which runs on the
//! worker thread of [`CurlClientState`]. What PHP reads with
//! `curl_getinfo()` is kept by the handler after each transfer step
//! ([`store_info`]), as the handle lives on the worker thread.
//!
//! libcurl does not follow redirects itself (`CURLOPT_FOLLOWLOCATION` is
//! off): when the header callback finds a redirect to follow, it keeps a
//! [`RedirectPlan`], the body of the redirect is dropped, and once that
//! transfer is done the worker gives the easy handle the new URL, method,
//! headers and proxy and adds it again. PHP changes these options from the
//! callback, which the safe curl API cannot do. The handler counts the
//! redirects and adds up the times of each transfer, as curl does.
//!
//! What PHP keeps in `CURLOPT_PRIVATE` (what the response waits for) is
//! [`HandlerState::wait_for`]. The status code comes from the status lines
//! (PHP reads `CURLINFO_RESPONSE_CODE`); the headers of a response to a
//! proxy's `CONNECT` are skipped as the debug callback sees the request.
//!
//! Not ported: HTTP/2 server push (pushed responses) and the
//! `peer_certificate_chain` info (the safe curl API has no
//! `CURLINFO_CERTINFO`).
//!
//! Upstream: symfony/http-client Response/CurlResponse.php

use std::any::Any;
use std::fmt;
use std::io::SeekFrom;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use curl::easy::{Auth, Easy2, Handler, InfoType, ReadError, SeekResult, WriteError};
use curl::multi::Easy2Handle;
use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock};
use psr_log::LoggerInterface;

use crate::callback::{self, Callback};
use crate::chunk::DataChunk;
use crate::contracts::{Response, ResponseInterface};
use crate::curl_http_client::{RedirectPlan, RedirectResolver};
use crate::exception::{Exception, Result};
use crate::http_client_trait::BodyCallback;
use crate::internal::client_state::{Activity, Multi};
use crate::internal::curl_client_state::{CurlClientState, CurlWorker, Pending, Shared};
use crate::internal::dechunker::add_trailer;
use crate::response::stream_wrapper::ResponseResource;
use crate::response::transport::{
    self, Core, Group, Inflate, TransportResponse, TransportStream, now, trim,
};

/// PHP's `(int) $ch`: a handle id.
static NEXT_ID: AtomicI64 = AtomicI64::new(1);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the response and its handler share.
#[derive(Debug)]
#[expect(clippy::struct_excessive_bools, reason = "the transfer's state flags")]
pub struct HandlerState {
    /// `CURLOPT_PRIVATE`: `H` (headers), `C` (content) or `_` (done),
    /// then the retry counter.
    pub wait_for: [u8; 2],
    /// `$debugBuffer`: curl's verbose output not read yet.
    pub debug: Vec<u8>,
    /// The last `curl_getinfo($ch)`.
    pub curl_info: PhpArray,
    /// The URL of the current transfer.
    pub url: Vec<u8>,
    /// The method of the current transfer (`effective_method`).
    pub method: String,
    /// `CURLINFO_REDIRECT_COUNT`.
    pub redirect_count: i64,
    /// The times of the transfers before the current one: total, name
    /// lookup, connect, TLS connect, pre-transfer, start of transfer.
    pub prior: [f64; 6],
    /// The redirect to follow once the current transfer is done.
    pub redirect: Option<RedirectPlan>,
    /// Whether the response is paused (`curl_pause($ch, CURLPAUSE_ALL)`).
    pub paused: bool,
    /// Whether the canary ran.
    pub closed: bool,
    /// `CURLINFO_HTTP_VERSION`, from the status line.
    pub http_version: i64,
    /// `CURLINFO_CONTENT_LENGTH_UPLOAD`.
    pub upload_length: f64,
    /// `CURLINFO_CAINFO` and `CURLINFO_CAPATH`.
    pub cainfo: Option<Vec<u8>>,
    pub capath: Option<Vec<u8>>,
}

/// The request body curl reads.
pub enum Body {
    /// A string body, given to curl, or none.
    None,
    /// `CURLOPT_READFUNCTION` over a stream, with where a seekable one
    /// starts.
    Resource(Resource, Option<i64>),
    /// `CURLOPT_READFUNCTION` over a callable: its `static $buffer` and
    /// `static $eof`.
    Callback {
        body: Value,
        buffer: Vec<u8>,
        eof: bool,
    },
}

/// The callbacks of one easy handle.
#[expect(clippy::struct_excessive_bools, reason = "the state of PHP's closures")]
pub struct CurlHandler {
    id: i64,
    core: Arc<Mutex<Core>>,
    state: Arc<Mutex<HandlerState>>,
    shared: Arc<Shared>,
    logger: Option<Arc<dyn LoggerInterface>>,
    /// `$options['max_redirects']`, lowered when a redirect cannot be
    /// resolved.
    max_redirects: i64,
    /// `isset($options['auth_ntlm'])`.
    auth_ntlm: bool,
    /// `$location`.
    location: Option<Vec<u8>>,
    /// `$resolveRedirect`.
    resolve_redirect: RedirectResolver,
    /// `$options['on_progress']`.
    on_progress: Option<Value>,
    body: Body,
    /// Whether curl read the body, so that sending it again needs a rewind.
    body_read: bool,
    /// `$checkProtocol`.
    check_protocol: bool,
    /// `CURLINFO_RESPONSE_CODE`.
    status: i64,
    /// Whether the headers that come are those of a `CONNECT` response.
    tunnel: bool,
    /// `$ntlmOriginKey`.
    ntlm_origin_key: Option<String>,
}

impl fmt::Debug for CurlHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CurlHandler")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// What a handler is made from.
pub struct HandlerOptions {
    pub shared: Arc<Shared>,
    pub logger: Option<Arc<dyn LoggerInterface>>,
    pub max_redirects: i64,
    pub auth_ntlm: bool,
    pub resolve_redirect: RedirectResolver,
    pub on_progress: Option<Value>,
    pub body: Body,
    pub url: Vec<u8>,
    pub method: String,
    pub upload_length: f64,
    pub cainfo: Option<Vec<u8>>,
    pub capath: Option<Vec<u8>>,
    pub ntlm_origin_key: Option<String>,
}

impl CurlHandler {
    /// A handler with a new handle id.
    pub fn new(options: HandlerOptions) -> Self {
        let state = HandlerState {
            wait_for: *b"H2",
            debug: Vec::new(),
            curl_info: PhpArray::new(),
            url: options.url,
            method: options.method,
            redirect_count: 0,
            prior: [0.0; 6],
            redirect: None,
            paused: false,
            closed: false,
            http_version: 0,
            upload_length: options.upload_length,
            cainfo: options.cainfo,
            capath: options.capath,
        };
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            core: Arc::new(Mutex::new(Core::default())),
            state: Arc::new(Mutex::new(state)),
            shared: options.shared,
            logger: options.logger,
            max_redirects: options.max_redirects,
            auth_ntlm: options.auth_ntlm,
            location: None,
            resolve_redirect: options.resolve_redirect,
            on_progress: options.on_progress,
            body: options.body,
            body_read: false,
            check_protocol: true,
            status: 0,
            tunnel: false,
            ntlm_origin_key: options.ntlm_origin_key,
        }
    }

    /// Whether the handler has an `on_progress` callback.
    pub const fn has_on_progress(&self) -> bool {
        self.on_progress.is_some()
    }

    fn push(&self, activity: Activity) {
        self.shared.multi.push(self.id, activity);
    }

    /// `$multi->handlesActivity[$id][] = null; ...[] = $e;`.
    fn fail(&self, error: Exception) {
        self.push(Activity::End(Some(error)));
    }

    /// `parseHeaderLine()`.
    #[expect(clippy::too_many_lines, reason = "one PHP method")]
    fn parse_header_line(&mut self, data: &[u8]) -> bool {
        if !data.ends_with(b"\n") {
            return false;
        }

        // A single line feed is a valid line terminator too, see RFC 9112 section 2.2
        let end = data
            .iter()
            .rposition(|b| !b"\r\n".contains(b))
            .map_or(0, |last| last + 1);
        let data = &[&data[..end], b"\r\n"].concat()[..];

        let wait_for = lock(&self.state).wait_for;
        if b'H' != wait_for[0] {
            // Header lines received after the body are trailer fields
            if b'C' == wait_for[0] {
                add_trailer(&mut lock(&self.core).trailers, data);
            }
            return true;
        }

        if self.tunnel {
            // Ignore headers from responses to CONNECT requests
            if b"\r\n" == data {
                self.tunnel = false;
            }
            return true;
        }

        let line = &data[..data.len() - 2];
        if line.starts_with(b"HTTP/")
            && let Some(code) = transport::status_code(line)
        {
            self.status = code;
            let version = line[5..].split(|&b| b == b' ').next().unwrap_or_default();
            lock(&self.state).http_version = match version {
                b"1.0" => 1,
                b"1.1" => 2,
                b"2" | b"2.0" => 3,
                b"3" => 30,
                _ => 0,
            };
        }
        let status_code = self.status;

        if b"\r\n" != data {
            // Regular header line: add it to the list
            {
                let mut core = lock(&self.core);
                let core = &mut *core;
                transport::add_response_headers(
                    &[line.to_vec()],
                    &mut core.info,
                    &mut core.headers,
                );
            }

            if !data.starts_with(b"HTTP/")
                && self.location.is_none()
                && data.len() >= 9
                && data[..9].eq_ignore_ascii_case(b"Location:")
            {
                // curl ignores empty Location headers
                self.location = Some(trim(&data[9..data.len() - 2]).to_vec())
                    .filter(|location| !location.is_empty());
            }
            return true;
        }

        // End of headers: handle informational responses, redirects, etc.

        if 200 > status_code {
            let headers = lock(&self.core).headers.clone();
            self.push(Activity::Chunk(Arc::new(DataChunk::informational(
                status_code,
                headers,
            ))));
            self.location = None;
            return true;
        }

        let http_method = {
            let mut core = lock(&self.core);
            core.info.insert("redirect_url", Value::Null);
            core.info("http_method")
                .to_php_string()
                .map_or_default(|s| s.to_string())
        };
        let redirect_count = lock(&self.state).redirect_count;
        let mut plan = None;

        if (300..400).contains(&status_code)
            && let Some(location) = self.location.clone()
        {
            let no_content =
                303 == status_code || ("POST" == http_method && matches!(status_code, 301 | 302));
            let current = lock(&self.state).url.clone();
            match self
                .resolve_redirect
                .resolve(&current, &location, no_content, redirect_count)
            {
                Err(e) => {
                    // Exceptions must be reported through the response, they cannot escape a curl callback
                    self.fail(e);
                    return false;
                }
                Ok(None) => {
                    self.max_redirects = redirect_count;
                }
                Ok(Some(mut next)) => {
                    let mut core = lock(&self.core);
                    core.info
                        .insert("redirect_url", Value::String(next.url.clone().into()));
                    if next.url.starts_with(b"http:") && current.starts_with(b"https:") {
                        self.max_redirects = redirect_count;
                    } else {
                        next.method = no_content.then(|| {
                            let method = if "HEAD" == http_method { "HEAD" } else { "GET" };
                            core.info.insert("http_method", Value::from(method));
                            method.to_owned()
                        });
                        plan = Some(next);
                    }
                }
            }
        }

        let ntlm_challenge = 401 == status_code && self.auth_ntlm && {
            let core = lock(&self.core);
            first_header(&core.headers, "www-authenticate")
                .is_some_and(|h| h.len() >= 5 && h[..5].eq_ignore_ascii_case(b"NTLM "))
        };

        if ntlm_challenge {
            // Continue with NTLM auth
        } else if !(300..400).contains(&status_code)
            || self.location.is_none()
            || redirect_count == self.max_redirects
        {
            // Headers and redirects completed, time to get the response's content
            self.push(Activity::Chunk(Arc::new(DataChunk::first(0))));
            let mut state = lock(&self.state);
            if "HEAD"
                == lock(&self.core)
                    .info("http_method")
                    .to_php_string()
                    .map_or_default(|s| s.to_string())
                || matches!(status_code, 204 | 304)
            {
                // no content expected
                state.wait_for = *b"_0";
                drop(state);
                lock(&self.core)
                    .info
                    .insert("trailers", Value::Array(PhpArray::new()));
                self.push(Activity::End(None));
            } else {
                state.wait_for[0] = b'C';
            }
        } else if let Some(plan) = plan {
            if let Some(logger) = &self.logger {
                logger.info(
                    &format!(
                        "Redirecting: \"{status_code} {}\"",
                        String::from_utf8_lossy(&plan.url)
                    ),
                    psr_log::Context::default(),
                );
            }
            lock(&self.state).redirect = Some(plan);
        }

        self.location = None;
        true
    }

    /// `readRequestBody()`, or `fread()` of a stream.
    fn read_body(&mut self, length: usize) -> Result<Vec<u8>> {
        self.body_read = true;
        match &mut self.body {
            Body::None => Ok(Vec::new()),
            Body::Resource(resource, _) => Ok(stream::fread(
                resource,
                i64::try_from(length).unwrap_or(i64::MAX),
            )?
            .ok_or_else(|| Exception::transport("Failed to read the request body stream."))?
            .as_bytes()
            .to_vec()),
            Body::Callback { body, buffer, eof } => {
                if !*eof && buffer.len() < length {
                    let data = if let Value::Object(object) = &*body
                        && let Some(callback) = object.downcast_ref::<BodyCallback>()
                    {
                        callback.read(length)?
                    } else {
                        let size = i64::try_from(length).unwrap_or(i64::MAX);
                        match callback::call(body, &[Value::Int(size)])? {
                            Value::String(data) => data.as_bytes().to_vec(),
                            other => {
                                return Err(Exception::transport(format!(
                                    "The return value of the \"body\" option callback must be a string, \"{}\" returned.",
                                    other.debug_type()
                                )));
                            }
                        }
                    };
                    *eof = data.is_empty();
                    buffer.extend_from_slice(&data);
                }
                let n = length.min(buffer.len());
                Ok(buffer.drain(..n).collect())
            }
        }
    }

    /// `fseek($body, $start + $offset)`, for a seekable stream.
    fn seek_body(&self, offset: u64) -> bool {
        matches!(&self.body, Body::Resource(body, Some(start))
            if i64::try_from(offset)
                .ok()
                .and_then(|offset| start.checked_add(offset))
                .is_some_and(|offset| stream::fseek(body, offset, 0).is_ok_and(|result| 0 == result)))
    }

    /// What libcurl does before it sends the body of a request again.
    fn rewind_body(&mut self) -> Result<()> {
        if self.body_read && !self.seek_body(0) {
            return Err(Exception::transport(
                "necessary data rewind was not possible",
            ));
        }
        self.body_read = false;
        Ok(())
    }
}

impl Handler for CurlHandler {
    fn header(&mut self, data: &[u8]) -> bool {
        self.parse_header_line(data)
    }

    fn write(&mut self, data: &[u8]) -> std::result::Result<usize, WriteError> {
        let (wait_for, follow, paused, closed) = {
            let state = lock(&self.state);
            (
                state.wait_for,
                state.redirect.is_some(),
                state.paused,
                state.closed,
            )
        };
        if follow || closed {
            // The body of a redirect, or of a closed response
            return Ok(data.len());
        }
        if paused {
            return Err(WriteError::Pause);
        }

        if self.check_protocol {
            if b'H' == wait_for[0] {
                let url = lock(&self.state).url.clone();
                self.fail(Exception::transport(
                    [b"Unsupported protocol for \"".as_slice(), &url, b"\""].concat(),
                ));
                return Ok(0);
            }
            self.check_protocol = false;
        }

        if self.shared.multi.lock().is_full(self.id) {
            self.shared.lock().paused_handles.insert(self.id);
            return Err(WriteError::Pause);
        }

        self.push(Activity::Data(data.to_vec()));
        Ok(data.len())
    }

    fn read(&mut self, data: &mut [u8]) -> std::result::Result<usize, ReadError> {
        if lock(&self.state).paused {
            return Err(ReadError::Pause);
        }
        match self.read_body(data.len()) {
            Ok(chunk) => {
                let n = chunk.len().min(data.len());
                data[..n].copy_from_slice(&chunk[..n]);
                Ok(n)
            }
            Err(e) => {
                self.fail(e);
                Err(ReadError::Abort)
            }
        }
    }

    /// `CURLOPT_SEEKFUNCTION`: curl sends the body again.
    fn seek(&mut self, whence: SeekFrom) -> SeekResult {
        if let SeekFrom::Start(offset) = whence
            && self.seek_body(offset)
        {
            SeekResult::Ok
        } else {
            SeekResult::CantSeek
        }
    }

    fn debug(&mut self, kind: InfoType, data: &[u8]) {
        let prefix: &[u8] = match kind {
            InfoType::Text => b"* ",
            InfoType::HeaderIn => b"< ",
            InfoType::HeaderOut => {
                if data.starts_with(b"CONNECT ") {
                    self.tunnel = true;
                }
                b"> "
            }
            _ => return,
        };
        let mut state = lock(&self.state);
        state.debug.extend_from_slice(prefix);
        state.debug.extend_from_slice(data);
    }

    fn progress(&mut self, dltotal: f64, dlnow: f64, _ultotal: f64, _ulnow: f64) -> bool {
        let Some(on_progress) = self.on_progress.clone() else {
            return true;
        };
        let info = {
            let mut state = lock(&self.state);
            let debug = std::mem::take(&mut state.debug);
            let mut curl_info = state.curl_info.clone();
            drop(state);
            #[expect(clippy::cast_possible_truncation, reason = "curl's byte counts")]
            let (downloaded, size) = (dlnow as i64, dltotal as i64);
            if !curl_info.is_empty() {
                #[expect(clippy::cast_precision_loss, reason = "curl's byte counts")]
                curl_info.insert("size_download", Value::Float(downloaded as f64));
            }
            let mut core = lock(&self.core);
            let mut text = bytes(&core.info("debug"));
            text.extend_from_slice(&debug);
            core.info.insert("debug", Value::String(text.into()));
            // $url + curl_getinfo($ch) + $info
            for (key, value) in core.info.iter() {
                if !curl_info.contains_key(key) {
                    curl_info.insert(key.clone(), value.clone());
                }
            }
            (downloaded, size, curl_info)
        };
        let (downloaded, size, info) = info;
        match callback::call(
            &on_progress,
            &[Value::Int(downloaded), Value::Int(size), Value::Array(info)],
        ) {
            Ok(_) => true,
            Err(e) => {
                self.fail(e);
                // Abort the request
                false
            }
        }
    }
}

/// Clears the paused flag of a handler (`curl_pause($ch, CURLPAUSE_CONT)`).
pub fn set_paused(handler: &CurlHandler, paused: bool) {
    lock(&handler.state).paused = paused;
}

fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_default(|s| s.as_bytes().to_vec())
}

/// `$headers[$name][0] ?? null`.
fn first_header(headers: &PhpArray, name: &str) -> Option<Vec<u8>> {
    match headers.get(&Key::from(name)) {
        Some(Value::Array(values)) => values.values().next().map(bytes),
        _ => None,
    }
}

/// The `curl_getinfo()` getters of an easy handle, in or out of the multi
/// handle.
pub trait Getters: InfoGetters {
    fn handler(&self) -> &CurlHandler;
}

/// The getters `curl_getinfo()` reads from libcurl.
pub trait InfoGetters {
    fn effective_url_bytes(&self) -> Option<Vec<u8>>;
    fn content_type_bytes(&self) -> Option<Vec<u8>>;
    fn response_code(&self) -> i64;
    fn header_size(&self) -> i64;
    fn request_size(&self) -> i64;
    fn filetime(&self) -> i64;
    fn times(&self) -> [f64; 6];
    fn upload_size(&self) -> f64;
    fn download_size(&self) -> f64;
    fn content_length_download(&self) -> f64;
    fn primary_ip(&self) -> Option<String>;
    fn primary_port(&self) -> i64;
    fn local_ip(&self) -> Option<String>;
    fn local_port(&self) -> i64;
    fn num_connects(&self) -> i64;
}

fn secs(d: std::result::Result<Duration, curl::Error>) -> f64 {
    d.map_or(0.0, |d| d.as_secs_f64())
}

macro_rules! impl_getters {
    ($ty:ty) => {
        impl Getters for $ty {
            fn handler(&self) -> &CurlHandler {
                self.get_ref()
            }
        }
        impl_info_getters!($ty);
    };
}

macro_rules! impl_info_getters {
    ($ty:ty) => {
        impl InfoGetters for $ty {
            fn effective_url_bytes(&self) -> Option<Vec<u8>> {
                self.effective_url_bytes()
                    .ok()
                    .flatten()
                    .map(<[u8]>::to_vec)
            }
            fn content_type_bytes(&self) -> Option<Vec<u8>> {
                self.content_type_bytes().ok().flatten().map(<[u8]>::to_vec)
            }
            fn response_code(&self) -> i64 {
                self.response_code().map_or(0, i64::from)
            }
            fn header_size(&self) -> i64 {
                self.header_size()
                    .map_or(0, |n| i64::try_from(n).unwrap_or(i64::MAX))
            }
            fn request_size(&self) -> i64 {
                self.request_size()
                    .map_or(0, |n| i64::try_from(n).unwrap_or(i64::MAX))
            }
            fn filetime(&self) -> i64 {
                self.filetime().ok().flatten().unwrap_or(-1)
            }
            fn times(&self) -> [f64; 6] {
                [
                    secs(self.total_time()),
                    secs(self.namelookup_time()),
                    secs(self.connect_time()),
                    secs(self.appconnect_time()),
                    secs(self.pretransfer_time()),
                    secs(self.starttransfer_time()),
                ]
            }
            fn upload_size(&self) -> f64 {
                self.upload_size().unwrap_or(0.0)
            }
            fn download_size(&self) -> f64 {
                self.download_size().unwrap_or(0.0)
            }
            fn content_length_download(&self) -> f64 {
                self.content_length_download().unwrap_or(-1.0)
            }
            fn primary_ip(&self) -> Option<String> {
                self.primary_ip().ok().flatten().map(str::to_owned)
            }
            fn primary_port(&self) -> i64 {
                self.primary_port().map_or(0, i64::from)
            }
            fn local_ip(&self) -> Option<String> {
                self.local_ip().ok().flatten().map(str::to_owned)
            }
            fn local_port(&self) -> i64 {
                self.local_port().map_or(0, i64::from)
            }
            fn num_connects(&self) -> i64 {
                self.num_connects()
                    .map_or(0, |n| i64::try_from(n).unwrap_or(i64::MAX))
            }
        }
    };
}

impl_getters!(Easy2<CurlHandler>);
impl_getters!(Easy2Handle<CurlHandler>);
impl_info_getters!(curl::easy::Easy);

/// curl's times are microseconds.
fn micros(t: f64) -> f64 {
    (t * 1e6).round() / 1e6
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "microseconds of a transfer"
)]
fn micros_int(t: f64) -> i64 {
    (t * 1e6).round() as i64
}

/// `curl_getinfo($ch)`, kept by the handler.
pub fn store_info<G: Getters>(easy: &G) {
    let handler = easy.handler();
    let mut state = lock(&handler.state);
    let info = curl_getinfo(easy, &state);
    state.curl_info = info;
}

/// `curl_getinfo($ch)` of a handle and what its handler knows of the
/// transfer.
#[expect(
    clippy::too_many_lines,
    reason = "the keys of PHP's curl_getinfo() array"
)]
pub fn curl_getinfo<G: InfoGetters + ?Sized>(easy: &G, state: &HandlerState) -> PhpArray {
    let leg = easy.times();
    let t: Vec<f64> = leg
        .iter()
        .zip(state.prior.iter())
        .map(|(a, b)| micros(a + b))
        .collect();
    let http_code = easy.response_code();
    let url = easy
        .effective_url_bytes()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| state.url.clone());
    let https = url.len() >= 6 && url[..6].eq_ignore_ascii_case(b"https:");
    let size_upload = easy.upload_size();
    let size_download = easy.download_size();
    let speed = |size: f64| {
        if 0.0 < leg[0] {
            (size / leg[0]).trunc()
        } else {
            0.0
        }
    };
    let upload_length = if 0 != http_code && state.upload_length < 0.0 {
        0.0
    } else {
        state.upload_length
    };

    let mut info = PhpArray::new();
    info.insert("url", Value::String(url.into()));
    info.insert(
        "content_type",
        easy.content_type_bytes()
            .map_or(Value::Null, |c| Value::String(c.into())),
    );
    info.insert("http_code", Value::Int(http_code));
    info.insert("header_size", Value::Int(easy.header_size()));
    info.insert("request_size", Value::Int(easy.request_size()));
    info.insert("filetime", Value::Int(easy.filetime()));
    info.insert("ssl_verify_result", Value::Int(0));
    info.insert("redirect_count", Value::Int(state.redirect_count));
    info.insert("total_time", Value::Float(t[0]));
    info.insert("namelookup_time", Value::Float(t[1]));
    info.insert("connect_time", Value::Float(t[2]));
    info.insert("pretransfer_time", Value::Float(t[4]));
    info.insert("size_upload", Value::Float(size_upload));
    info.insert("size_download", Value::Float(size_download));
    info.insert("speed_download", Value::Float(speed(size_download)));
    info.insert("speed_upload", Value::Float(speed(size_upload)));
    info.insert(
        "download_content_length",
        Value::Float(easy.content_length_download()),
    );
    info.insert("upload_content_length", Value::Float(upload_length));
    info.insert("starttransfer_time", Value::Float(t[5]));
    info.insert("redirect_time", Value::Float(micros(state.prior[0])));
    info.insert("redirect_url", Value::from(""));
    let primary_ip = easy.primary_ip().unwrap_or_default();
    let local_ip = easy.local_ip().unwrap_or_default();
    // curl gives -1 as the ports of a transfer that did not connect.
    let primary_port = if primary_ip.is_empty() {
        0
    } else {
        easy.primary_port()
    };
    let local_port = if local_ip.is_empty() {
        0
    } else {
        easy.local_port()
    };
    info.insert("primary_ip", Value::from(primary_ip.as_str()));
    info.insert("certinfo", Value::Array(PhpArray::new()));
    info.insert("primary_port", Value::Int(primary_port));
    info.insert("local_ip", Value::from(local_ip.as_str()));
    info.insert("local_port", Value::Int(local_port));
    info.insert("http_version", Value::Int(state.http_version));
    let connected = 0 != http_code;
    info.insert(
        "protocol",
        Value::Int(match (connected, https) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        }),
    );
    info.insert("ssl_verifyresult", Value::Int(0));
    info.insert(
        "scheme",
        Value::from(match (connected, https) {
            (false, _) => "",
            (true, false) => "HTTP",
            (true, true) => "HTTPS",
        }),
    );
    info.insert("appconnect_time_us", Value::Int(micros_int(t[3])));
    info.insert("connect_time_us", Value::Int(micros_int(t[2])));
    info.insert("namelookup_time_us", Value::Int(micros_int(t[1])));
    info.insert("pretransfer_time_us", Value::Int(micros_int(t[4])));
    info.insert("redirect_time_us", Value::Int(micros_int(state.prior[0])));
    info.insert("starttransfer_time_us", Value::Int(micros_int(t[5])));
    info.insert("total_time_us", Value::Int(micros_int(t[0])));
    info.insert("effective_method", Value::from(state.method.as_str()));
    let path = |p: &Option<Vec<u8>>| Value::String(p.clone().unwrap_or_default().into());
    info.insert("capath", path(&state.capath));
    info.insert("cainfo", path(&state.cainfo));
    info
}

/// The response's error for a transfer curl reports done.
fn transfer_error(error: &curl::Error, url: &[u8]) -> Exception {
    let message = match error.extra_description() {
        Some(extra) if !extra.is_empty() => extra.to_owned(),
        _ => error.description().to_owned(),
    };
    let mut message = message.into_bytes();
    if let Some(first) = message.first_mut() {
        first.make_ascii_uppercase();
    }
    message.extend_from_slice(b" for \"");
    message.extend_from_slice(url);
    message.extend_from_slice(b"\".");
    Exception::transport(message)
}

/// `CURLE_SEND_ERROR`, `CURLE_RECV_ERROR`, `CURLE_HTTP2`,
/// `CURLE_HTTP2_STREAM`.
const RETRYABLE: [curl_sys::CURLcode; 4] = [
    curl_sys::CURLE_SEND_ERROR,
    curl_sys::CURLE_RECV_ERROR,
    16,
    92,
];

/// The job of `perform()` on the worker thread: `curl_multi_exec()`, then
/// what PHP does for each `CURLMSG_DONE`.
pub fn perform_job(worker: &mut CurlWorker) -> Option<Exception> {
    worker.apply_pending();
    worker.resume_read();
    let error = worker
        .multi
        .perform()
        .err()
        .map(|e| Exception::transport(e.description().to_owned()));

    let mut done = Vec::new();
    {
        let attached = &worker.attached;
        worker.multi.messages(|message| {
            let Ok(token) = message.token() else {
                return;
            };
            let id = i64::try_from(token).unwrap_or(-1);
            if let Some(handle) = attached.get(&id)
                && let Some(result) = message.result_for2(handle)
            {
                done.push((id, result));
            }
        });
    }
    worker.apply_pending();

    for (id, result) in done {
        transfer_done(worker, id, result);
    }
    worker.apply_pending();

    for handle in worker.attached.values() {
        store_info(handle);
    }
    error
}

/// What PHP does for one `CURLMSG_DONE`.
fn transfer_done(worker: &mut CurlWorker, id: i64, result: std::result::Result<(), curl::Error>) {
    let Some(handle) = worker.attached.get(&id) else {
        return;
    };
    store_info(handle);
    let handler = handle.get_ref();
    let state = Arc::clone(&handler.state);
    let core = Arc::clone(&handler.core);
    let multi = handler.shared.multi.clone();
    let wait_for = lock(&state).wait_for;

    // A redirect to follow: the transfer of its body is done.
    let plan = lock(&state).redirect.take();
    if let Some(plan) = plan
        && result.is_ok()
    {
        follow(worker, id, &plan);
        return;
    }

    let curl_code = result
        .as_ref()
        .err()
        .map_or(curl_sys::CURLE_OK, curl::Error::code);

    if retry_ntlm_on_fresh_connection(worker, id, curl_code) {
        return;
    }

    if RETRYABLE.contains(&curl_code)
        && b'0' != wait_for[1]
        && b'C' != wait_for[0]
        && let Some(mut easy) = worker.detach(id)
    {
        {
            let mut state = lock(&state);
            // decrement the retry counter
            state.wait_for[1] -= 1;
            drop(state);
            let _ = easy.forbid_reuse(true);
            if worker.attach(id, easy) {
                return;
            }
        }
    }

    let Some(handle) = worker.attached.get(&id) else {
        // The handle was dropped by a failed retry: its error is reported.
        return;
    };
    let http_code = lock(&core).http_code();
    if curl_sys::CURLE_RECV_ERROR == curl_code && b'H' == wait_for[0] && 400 <= http_code {
        multi.push(id, Activity::Chunk(Arc::new(DataChunk::first(0))));
        lock(&state).wait_for = [b'C', wait_for[1]];
    } else if curl_sys::CURLE_OK == curl_code
        && b'H' == wait_for[0]
        && (401 != InfoGetters::response_code(handle) || !handle.get_ref().auth_ntlm)
    {
        // libcurl reports success when the connection closes before the end of the headers; a 401 ends in this state when curl gives up an NTLM handshake
        let url =
            InfoGetters::effective_url_bytes(handle).unwrap_or_else(|| lock(&state).url.clone());
        let error = transport::connection_closed(&Value::String(url.into()));
        multi.push(id, Activity::End(Some(error)));
        return;
    }
    let wait_for = lock(&state).wait_for;

    let url = InfoGetters::effective_url_bytes(handle).unwrap_or_else(|| lock(&state).url.clone());
    #[expect(clippy::float_cmp, reason = "PHP's === on curl's sizes")]
    let ok = match &result {
        Ok(()) => true,
        Err(e) => {
            e.is_too_many_redirects()
                || b"_0" == &wait_for
                || InfoGetters::download_size(handle)
                    == InfoGetters::content_length_download(handle)
                || (b'C' == wait_for[0]
                    && e.extra_description()
                        == Some("OpenSSL SSL_read: SSL_ERROR_SYSCALL, errno 0")
                    && -1.0 == InfoGetters::content_length_download(handle)
                    && match lock(&core).headers.get(&Key::from("connection")) {
                        Some(Value::Array(values)) => values
                            .values()
                            .any(|v| bytes(v).eq_ignore_ascii_case(b"close")),
                        _ => false,
                    })
        }
    };
    let error = match result {
        Err(e) if !ok => Some(transfer_error(&e, &url)),
        _ => None,
    };
    multi.push(id, Activity::End(error));
}

/// `retryNtlmOnFreshConnection()`.
fn retry_ntlm_on_fresh_connection(
    worker: &mut CurlWorker,
    id: i64,
    code: curl_sys::CURLcode,
) -> bool {
    let Some(handle) = worker.attached.get(&id) else {
        return false;
    };
    let handler = handle.get_ref();
    let Some(origin_key) = handler.ntlm_origin_key.clone() else {
        return false;
    };
    // CURLINFO_HTTPAUTH_AVAIL has no getter: the server's challenge says
    // whether NTLM is offered.
    let ntlm_available = match lock(&handler.core)
        .headers
        .get(&Key::from("www-authenticate"))
    {
        Some(Value::Array(values)) => values.values().any(|v| {
            let v = bytes(v);
            v.len() >= 4 && v[..4].eq_ignore_ascii_case(b"NTLM")
        }),
        _ => false,
    };
    if curl_sys::CURLE_OK != code
        || 401 != InfoGetters::response_code(handle)
        || !ntlm_available
        || 0 != InfoGetters::num_connects(handle)
        || worker
            .shared
            .lock()
            .ntlm_requires_fresh_connection
            .contains(&origin_key)
    {
        return false;
    }

    let logger = handler.logger.clone();
    worker
        .shared
        .lock()
        .ntlm_requires_fresh_connection
        .push(origin_key.clone());
    if let Some(logger) = logger {
        logger.info(
            &format!(
                "Discarding NTLM-deauthenticated connection to \"{origin_key}\" and retrying on a fresh one"
            ),
            psr_log::Context::default(),
        );
    }
    let Some(mut easy) = worker.detach(id) else {
        return false;
    };
    let _ = easy.forbid_reuse(true);
    let _ = easy.fresh_connect(true);
    worker.attach(id, easy)
}

/// Follows a redirect: the new transfer on the same easy handle.
fn follow(worker: &mut CurlWorker, id: i64, plan: &RedirectPlan) {
    let Some(mut easy) = worker.detach(id) else {
        return;
    };
    let leg = easy.times();
    {
        let mut state = lock(&easy.get_ref().state);
        for (prior, t) in state.prior.iter_mut().zip(leg) {
            *prior += t;
        }
        state.redirect_count += 1;
        state.url.clone_from(&plan.url);
        if let Some(method) = &plan.method {
            state.method.clone_from(method);
        }
    }
    {
        let handler = easy.get_mut();
        handler.check_protocol = true;
        handler.location = None;
    }

    let scheme_ok = {
        let url = &plan.url;
        (url.len() >= 5 && url[..5].eq_ignore_ascii_case(b"http:"))
            || (url.len() >= 6 && url[..6].eq_ignore_ascii_case(b"https:"))
    };
    let applied = if scheme_ok {
        apply_plan(&mut easy, plan)
    } else {
        let scheme = plan.url.split(|&b| b == b':').next().unwrap_or_default();
        Err(Exception::transport(
            [
                b"Protocol \"".as_slice(),
                scheme,
                b"\" not supported or disabled in libcurl for \"",
                &plan.url,
                b"\".",
            ]
            .concat(),
        ))
    };
    match applied {
        Ok(()) => {
            worker.attach(id, easy);
        }
        Err(e) => {
            store_info(&easy);
            worker.shared.multi.push(id, Activity::End(Some(e)));
            // The handle is put back out of the multi handle, so that
            // getInfo() still reads it.
            worker.detached.insert(id, easy);
        }
    }
}

/// The options PHP changes on the handle for a redirect.
fn apply_plan(easy: &mut Easy2<CurlHandler>, plan: &RedirectPlan) -> Result<()> {
    let fail = |e: curl::Error| Exception::transport(e.description().to_owned());
    easy.url(&String::from_utf8_lossy(&plan.url))
        .map_err(fail)?;
    if plan.method.is_none() {
        easy.get_mut().rewind_body()?;
    }
    if let Some(method) = &plan.method {
        easy.get(true).map_err(fail)?;
        if "HEAD" == method {
            easy.nobody(true).map_err(fail)?;
        }
        easy.custom_request(method).map_err(fail)?;
        // The body is not sent any more: a later redirect needs no rewind.
        easy.get_mut().body_read = false;
    }
    if let Some(headers) = &plan.headers {
        let mut list = curl::easy::List::new();
        for h in headers {
            list.append(&String::from_utf8_lossy(h)).map_err(fail)?;
        }
        easy.http_headers(list).map_err(fail)?;
    }
    if let Some(connect_to) = &plan.connect_to {
        let mut list = curl::easy::List::new();
        for entry in connect_to {
            list.append(entry).map_err(fail)?;
        }
        easy.connect_to(list).map_err(fail)?;
    }
    if let Some(origin) = &easy.get_ref().ntlm_origin_key {
        let mut auth = Auth::new();
        auth.ntlm(*origin == plan.origin);
        easy.http_auth(&auth).map_err(fail)?;
    }
    easy.proxy(&plan.proxy).map_err(fail)?;
    Ok(())
}

/// The fields of `CurlResponse`.
#[derive(Debug)]
#[expect(clippy::struct_excessive_bools, reason = "the response's state flags")]
struct Fields {
    /// Whether the canary still has its canceller.
    canary: bool,
    /// `$finalInfo`.
    final_info: Option<PhpArray>,
    /// Set on the twin `Drop` makes, which must not make another one.
    destructing: bool,
}

/// `CurlResponse`.
pub struct CurlResponse {
    this: Weak<Self>,
    core: Arc<Mutex<Core>>,
    state: Arc<Mutex<HandlerState>>,
    multi: Arc<CurlClientState>,
    id: i64,
    fields: Mutex<Fields>,
}

impl CurlResponse {
    /// `new CurlResponse($multi, $ch, $options, $logger, $method,
    /// $resolveRedirect, $curlVersion, $originalUrl, $ntlmOriginKey)`:
    /// the handler holds the redirect resolver and the origin key.
    #[expect(clippy::too_many_lines, reason = "PHP's constructor")]
    pub(crate) fn new(
        multi: Arc<CurlClientState>,
        mut easy: Easy2<CurlHandler>,
        options: &PhpArray,
        method: &str,
        original_url: &[u8],
    ) -> Arc<Self> {
        let _ = easy.verbose(true);
        let handler = easy.get_ref();
        let id = handler.id;
        let core = Arc::clone(&handler.core);
        let state = Arc::clone(&handler.state);
        let on_progress = handler.has_on_progress();
        let option = |name: &str| options.get(&Key::from(name)).cloned().unwrap_or_default();

        {
            let mut core = lock(&core);
            core.id = Some(id);
            core.initializer = true;
            core.should_buffer = match option("buffer") {
                Value::Null => Value::Bool(true),
                other => other,
            };
            core.timeout =
                php2rs_compatibility_tools::value::numeric::float_cast(&option("timeout"));
            core.info.insert("http_method", Value::from(method));
            core.info.insert("user_data", option("user_data"));
            core.info.insert("max_duration", option("max_duration"));
            core.info
                .insert("max_connect_duration", option("max_connect_duration"));
            core.info
                .insert("start_time", Value::Float(clock::microtime()));
            core.info
                .insert("original_url", Value::String(original_url.into()));
        }

        // Used to keep track of what we're waiting for
        let http_version = match option("http_version") {
            Value::Null => 1.1,
            v => php2rs_compatibility_tools::value::numeric::float_cast(&v),
        };
        lock(&state).wait_for = if ["GET", "HEAD", "OPTIONS", "TRACE", "QUERY"].contains(&method)
            && 1.0 < http_version
        {
            *b"H2"
        } else {
            *b"H0"
        };

        let exec_counter = multi.lock().exec_counter;
        let weak = Arc::downgrade(&multi);
        let paused_state = Arc::clone(&state);
        let pause_expiry = Arc::clone(&lock(&core).pause_expiry);
        let pause_handler = Callback::object(move |arguments| {
            let duration = arguments
                .first()
                .map_or(0.0, php2rs_compatibility_tools::value::numeric::float_cast);
            let Some(multi) = weak.upgrade() else {
                return Ok(Value::Null);
            };
            if 0.0 < duration {
                let detach = exec_counter == multi.lock().exec_counter;
                let expiry = duration + now();
                *lock(&pause_expiry) = expiry;
                {
                    let mut fields = multi.lock();
                    if let Some(entry) = fields.pause_expiries.iter_mut().find(|(j, _)| *j == id) {
                        entry.1 = expiry;
                    } else {
                        fields.pause_expiries.push((id, expiry));
                    }
                    fields.pause_expiries.sort_by(|a, b| a.1.total_cmp(&b.1));
                }
                lock(&paused_state).paused = true;
                if detach {
                    multi.submit(Pending::Detach(id));
                }
            } else {
                {
                    let mut pause_expiry = lock(&pause_expiry);
                    *pause_expiry = pause_expiry.min(now());
                }
                multi.lock().pause_expiries.retain(|(j, _)| *j != id);
                lock(&paused_state).paused = false;
                multi.submit(Pending::Resume(id));
            }
            Ok(Value::Null)
        });
        {
            let mut core = lock(&core);
            core.info.insert("pause_handler", pause_handler);
            let accept_encoding = matches!(
                option("normalized_headers"),
                Value::Array(headers) if headers.contains_key(&Key::from("accept-encoding"))
            );
            core.inflate = if accept_encoding {
                Inflate::Off
            } else {
                Inflate::Allowed
            };
        }

        if on_progress {
            let _ = easy.progress(true);
        }
        store_info(&easy);

        let response = Arc::new_cyclic(|this| Self {
            this: this.clone(),
            core,
            state,
            multi,
            id,
            fields: Mutex::new(Fields {
                canary: true,
                final_info: None,
                destructing: false,
            }),
        });

        // Schedule the request in a non-blocking way
        {
            let mut client_state = response.multi.multi().lock();
            client_state.last_timeout = None;
            client_state.open_handles.insert(id);
        }
        response.multi.submit(Pending::Attach(id, Box::new(easy)));

        response
    }

    fn arc(&self) -> Arc<Self> {
        self.this
            .upgrade()
            .unwrap_or_else(|| unreachable!("a response method runs on a live response"))
    }

    fn fields(&self) -> MutexGuard<'_, Fields> {
        lock(&self.fields)
    }

    /// `\WeakReference::create($this->handle)`: what the response shares
    /// with its curl handle, to see when the handle is released.
    pub fn handle(&self) -> Weak<Mutex<HandlerState>> {
        Arc::downgrade(&self.state)
    }

    /// `CurlResponse::stream($responses, $timeout)`.
    pub fn stream(responses: Vec<Arc<Self>>, timeout: Option<f64>) -> TransportStream<Self> {
        TransportStream::new(responses, timeout)
    }

    /// The id of the handle (`(int) $ch`).
    pub const fn id(&self) -> i64 {
        self.id
    }

    /// `select($multi, $timeout)`.
    pub fn select_with(multi: &CurlClientState, timeout: f64) -> i32 {
        multi
            .run(move |worker| worker.select(timeout))
            .unwrap_or(-1)
    }

    /// The canceller of `$canary`.
    fn canary(&self) {
        {
            let mut fields = self.fields();
            if !fields.canary {
                return;
            }
            fields.canary = false;
        }
        {
            let mut fields = self.multi.lock();
            fields.pause_expiries.retain(|(j, _)| *j != self.id);
            fields.paused_handles.remove(&self.id);
        }
        {
            let mut client_state = self.multi.multi().lock();
            client_state.open_handles.remove(&self.id);
            client_state.handles_activity.remove(&self.id);
            client_state.streaming_responses.remove(&self.id);
        }
        {
            let mut state = lock(&self.state);
            state.wait_for = *b"_0";
            state.closed = true;
        }

        let performing = {
            let mut fields = self.multi.lock();
            fields.has_closed = true;
            fields.pending.push(Pending::Remove(self.id));
            fields.performing
        };

        if !performing {
            // Removing an unfinished handle calls the progress function one last time
            self.multi.remove_handles();
        }
    }

    /// `getInfo()` without `$type`.
    fn info(&self) -> PhpArray {
        let mut fields = self.fields();
        if let Some(info) = &fields.final_info {
            return info.clone();
        }
        let (curl_info, debug, wait_for) = {
            let mut state = lock(&self.state);
            (
                state.curl_info.clone(),
                std::mem::take(&mut state.debug),
                state.wait_for,
            )
        };
        let mut core = lock(&self.core);
        let mut info = array_merge(&core.info, &curl_info);
        info.insert(
            "redirect_url",
            core.info
                .get(&Key::from("redirect_url"))
                .cloned()
                .unwrap_or_default(),
        );
        let mut text = bytes(&info.get(&Key::from("debug")).cloned().unwrap_or_default());
        text.extend_from_slice(&debug);
        info.insert("debug", Value::String(text.into()));
        core.info = array_merge(&core.info, &info);

        if b'H' != wait_for[0] && b'C' != wait_for[0] {
            fields.final_info = Some(info.clone());
        }
        info
    }

    /// The URL of the current transfer.
    fn current_url(&self) -> Vec<u8> {
        let state = lock(&self.state);
        match state.curl_info.get(&Key::from("url")) {
            Some(Value::String(url)) if !url.as_bytes().is_empty() => url.as_bytes().to_vec(),
            _ => state.url.clone(),
        }
    }

    /// `getContent()`: `$performing` is set while it reads a completed
    /// response.
    fn with_performing<T>(&self, f: impl FnOnce() -> T) -> T {
        let done = b"_0" == &lock(&self.state).wait_for;
        let performing = {
            let mut fields = self.multi.lock();
            let performing = fields.performing;
            fields.performing = performing || done;
            performing
        };
        let result = f();
        self.multi.lock().performing = performing;
        if !performing {
            self.multi.remove_handles();
        }
        result
    }
}

/// `array_merge($a, $b)` for string keys.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = a.clone();
    for (key, value) in b.iter() {
        merged.insert(key.clone(), value.clone());
    }
    merged
}

impl TransportResponse for CurlResponse {
    fn core(&self) -> &Mutex<Core> {
        &self.core
    }

    fn handle(&self) -> Response {
        self.arc()
    }

    fn initializer(&self) -> bool {
        b'H' == lock(&self.state).wait_for[0]
    }

    fn url(&self) -> Value {
        Value::String(self.current_url().into())
    }

    fn total_time(&self) -> f64 {
        lock(&self.state)
            .curl_info
            .get(&Key::from("total_time"))
            .map_or(0.0, php2rs_compatibility_tools::value::numeric::float_cast)
    }

    fn schedule(response: &Arc<Self>, running: &mut Vec<Group<Self>>) -> Result<()> {
        let multi = response.multi.multi();
        let index = if let Some(index) = running.iter().position(|g| g.multi.same(multi)) {
            index
        } else {
            running.push(Group {
                multi: multi.clone(),
                responses: Vec::new(),
            });
            running.len() - 1
        };
        let group = &mut running[index];
        if let Some(entry) = group.responses.iter_mut().find(|(j, _)| *j == response.id) {
            entry.1 = Arc::clone(response);
        } else {
            group.responses.push((response.id, Arc::clone(response)));
        }

        if b"_0" == &lock(&response.state).wait_for {
            // Response already completed
            let error = lock(&response.core).error().map(Exception::transport);
            multi.push(response.id, Activity::End(error));
        }
        Ok(())
    }

    fn perform(multi: &Multi, responses: &[(i64, Arc<Self>)]) {
        let Some((_, first)) = responses.first() else {
            return;
        };
        let state = Arc::clone(&first.multi);
        let performing = {
            let mut fields = state.lock();
            let performing = fields.performing;
            if !performing {
                fields.performing = true;
                fields.exec_counter = fields.exec_counter.wrapping_add(1);
            }
            performing
        };
        if performing || state.is_worker_thread() {
            if !performing {
                state.lock().performing = false;
            }
            let message = [
                b"Userland callback cannot use the client nor the response while processing \""
                    .as_slice(),
                &first.current_url(),
                b"\".",
            ]
            .concat();
            multi.push(first.id, Activity::End(Some(Exception::transport(message))));
            return;
        }

        multi.set_streaming(responses);
        let result = state.run(perform_job);
        state.lock().performing = false;
        state.remove_handles();
        if let Some(Some(error)) = result {
            multi.push(first.id, Activity::End(Some(error)));
        }
    }

    fn select(_multi: &Multi, responses: &[(i64, Arc<Self>)], timeout: f64) -> i32 {
        let Some((_, first)) = responses.first() else {
            return -1;
        };
        Self::select_with(&first.multi, timeout)
    }

    fn close(&self) {
        self.canary();
        lock(&self.core).inflate = Inflate::Off;
    }
}

impl ResponseInterface for CurlResponse {
    fn get_status_code(&self) -> Result<i64> {
        transport::get_status_code(&self.arc())
    }

    fn get_headers(&self, throw: bool) -> Result<PhpArray> {
        transport::get_headers(&self.arc(), throw)
    }

    fn get_content(&self, throw: bool) -> Result<PhpString> {
        let this = self.arc();
        self.with_performing(|| transport::get_content(&this, throw))
    }

    fn to_array(&self, throw: bool) -> Result<PhpArray> {
        let this = self.arc();
        self.with_performing(|| transport::to_array(&this, throw))
    }

    fn cancel(&self) {
        transport::cancel(self);
    }

    fn get_info(&self, info_type: Option<&str>) -> Value {
        let info = self.info();
        match info_type {
            Some(name) => info.get(&Key::from(name)).cloned().unwrap_or_default(),
            None => Value::Array(info),
        }
    }

    fn destruct(self: Arc<Self>) -> Result<()> {
        transport::do_destruct(&self)
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }

    fn to_stream(self: Arc<Self>, throw: bool) -> Option<Result<ResponseResource>> {
        Some(transport::to_stream(&self, throw))
    }
}

impl fmt::Debug for CurlResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Symfony\\Component\\HttpClient\\Response\\CurlResponse")
    }
}

impl Drop for CurlResponse {
    fn drop(&mut self) {
        let fields = self
            .fields
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        if fields.destructing {
            self.canary();
            return;
        }

        // doDestruct() on a twin that shares this response's state.
        let twin_fields = Fields {
            canary: std::mem::replace(&mut fields.canary, false),
            final_info: fields.final_info.take(),
            destructing: true,
        };
        let twin = Arc::new_cyclic(|this| Self {
            this: this.clone(),
            core: Arc::clone(&self.core),
            state: Arc::clone(&self.state),
            multi: Arc::clone(&self.multi),
            id: self.id,
            fields: Mutex::new(twin_fields),
        });
        // Rust cannot throw from a destructor: the error is lost.
        let _ = transport::do_destruct(&twin);
    }
}

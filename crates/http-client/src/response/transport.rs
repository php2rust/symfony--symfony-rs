//! Port of Symfony\Component\HttpClient\Response\TransportResponseTrait.php
//! and CommonResponseTrait.php: the state every transport-level response
//! keeps, its event loop, and `getContent()`, `toArray()`, the HTTP status
//! check and the lazy start.
//!
//! PHP's event loop is a generator; here it is [`TransportStream`], an
//! iterator that keeps the generator's position (the client state group,
//! the response, the activity list being drained) between items. A
//! response class implements [`TransportResponse`]: PHP's abstract
//! `schedule()`, `perform()`, `select()` and `close()`.
//!
//! `CommonResponseTrait`'s methods are generic over [`CommonResponse`],
//! which every [`TransportResponse`] implements and `AsyncResponse` too.
//!
//! Not ported yet: the logger.
//!
//! Upstream: symfony/http-client Response/TransportResponseTrait.php Response/CommonResponseTrait.php

use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::callback;
use crate::chunk::{DataChunk, ErrorChunk};
use crate::contracts::{Chunk, Response, ResponseInterface, ResponseStream};
use crate::exception::{Exception, Kind, Result};
use crate::internal::client_state::{Activity, Multi};
use crate::response::stream_wrapper::{ResponseResource, StreamWrapper};

/// The state of `TransportResponseTrait` and `CommonResponseTrait`.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the PHP traits"
)]
pub struct Core {
    /// `$headers`: values by lower-case name.
    pub headers: PhpArray,
    /// `$info`.
    pub info: PhpArray,
    /// `$id`, once the response was issued by its client.
    pub id: Option<i64>,
    /// `$timeout`: the idle timeout.
    pub timeout: f64,
    /// `$didTimeout`.
    pub did_timeout: bool,
    /// Whether `$initializer` is still set.
    pub initializer: bool,
    /// `$shouldBuffer`: `true`, `false`, a stream, a closure, or `null`
    /// once the headers arrived.
    pub should_buffer: Value,
    /// `$content`: the buffer.
    pub content: Option<Resource>,
    /// `$offset`: bytes of body read so far.
    pub offset: i64,
    /// `$jsonData`.
    pub json_data: Option<PhpArray>,
    /// `$inflate`.
    pub inflate: Inflate,
    /// `$trailers`: the trailer fields the transport collected, published as
    /// the `trailers` info once the response completes.
    pub trailers: PhpArray,
    /// `$pauseExpiry`: when the response resumes, or was resumed; `0.0`
    /// when it was never paused.
    pub pause_expiry: Arc<Mutex<f64>>,
    /// `$maxDurationExpiry`: `0.0` until a pause made the client count the
    /// `max_duration` itself.
    pub max_duration_expiry: f64,
}

/// `$inflate`: whether a gzip body may be decoded, then the decoder.
#[derive(Default)]
pub enum Inflate {
    /// `null` or `false`: the body is passed on as it is.
    #[default]
    Off,
    /// `true`: decode a gzip body once the headers say so.
    Allowed,
    /// `inflate_init(ZLIB_ENCODING_GZIP)`.
    Gzip(Box<flate2::write::GzDecoder<Vec<u8>>>),
}

impl std::fmt::Debug for Inflate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Off => "Off",
            Self::Allowed => "Allowed",
            Self::Gzip(_) => "Gzip",
        })
    }
}

impl Inflate {
    /// `inflate($inflate, $data)`: decodes a part of a gzip body, which
    /// can be made of several members (RFC 1952, section 2.2); `None` on a
    /// decoding error.
    fn add(&mut self, chunk: &[u8]) -> Option<Vec<u8>> {
        use std::io::Write as _;
        match self {
            Self::Gzip(decoder) => {
                let mut inflated = Vec::new();
                let mut rest = chunk;
                while let Some(&first) = rest.first() {
                    let written = decoder.write(rest).ok()?;
                    rest = rest.get(written..).unwrap_or_default();
                    if 0 != written {
                        continue;
                    }
                    // The member is complete. What follows the last member
                    // is ignored.
                    if 0x1f != first {
                        break;
                    }
                    let next = Box::new(flate2::write::GzDecoder::new(Vec::new()));
                    inflated.extend(std::mem::replace(decoder, next).finish().ok()?);
                }
                decoder.flush().ok()?;
                inflated.append(decoder.get_mut());
                Some(inflated)
            }
            _ => Some(chunk.to_vec()),
        }
    }
}

impl Default for Core {
    fn default() -> Self {
        let mut info = PhpArray::new();
        info.insert("response_headers", Value::Array(PhpArray::new()));
        info.insert("http_code", Value::Int(0));
        info.insert("error", Value::Null);
        info.insert("canceled", Value::Bool(false));
        Self {
            headers: PhpArray::new(),
            info,
            id: None,
            timeout: 0.0,
            did_timeout: false,
            initializer: false,
            should_buffer: Value::Null,
            content: None,
            offset: 0,
            json_data: None,
            inflate: Inflate::Off,
            trailers: PhpArray::new(),
            pause_expiry: Arc::default(),
            max_duration_expiry: 0.0,
        }
    }
}

impl Core {
    /// `$this->info[$name] ?? null`.
    pub fn info(&self, name: &str) -> Value {
        self.info.get(&Key::from(name)).cloned().unwrap_or_default()
    }

    /// `$this->info['error']`, when set.
    pub fn error(&self) -> Option<PhpString> {
        match self.info("error") {
            Value::Null => None,
            other => Some(other.to_php_string().unwrap_or_default()),
        }
    }

    /// `$pauseExpiry`.
    pub fn pause_expiry(&self) -> f64 {
        *self
            .pause_expiry
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this->info['http_code']`.
    pub fn http_code(&self) -> i64 {
        php2rs_compatibility_tools::value::numeric::int_cast(&self.info("http_code"))
    }
}

/// `addResponseHeaders($responseHeaders, $info, $headers)`: status lines
/// set `http_code` and start the headers again; other lines are added by
/// lower-case name; every line goes to `info['response_headers']`.
pub fn add_response_headers(
    response_headers: &[Vec<u8>],
    info: &mut PhpArray,
    headers: &mut PhpArray,
) {
    add_response_headers_debug(response_headers, info, headers, &mut Vec::new());
}

/// `addResponseHeaders($responseHeaders, $info, $headers, $debug)`: also
/// logs each line to `debug`, as curl's verbose output does.
pub fn add_response_headers_debug(
    response_headers: &[Vec<u8>],
    info: &mut PhpArray,
    headers: &mut PhpArray,
    debug: &mut Vec<u8>,
) {
    let mut lines = match info.get_mut(&Key::from("response_headers")) {
        Some(Value::Array(lines)) => mem::take(lines),
        _ => PhpArray::new(),
    };
    for h in response_headers {
        if let Some(code) = status_code(h) {
            if !headers.is_empty() {
                debug.extend_from_slice(b"< \r\n");
                *headers = PhpArray::new();
            }
            info.insert("http_code", Value::Int(code));
        } else if let Some(colon) = h.iter().position(|&b| b == b':') {
            let name = Key::from_bytes(&h[..colon].to_ascii_lowercase());
            let value = trim_start(&h[colon + 1..]);
            push_header(headers, name, Value::String(value.into()));
        }
        debug.extend_from_slice(b"< ");
        debug.extend_from_slice(h);
        debug.extend_from_slice(b"\r\n");
        let _ = lines.push(Value::String(h.as_slice().into()));
    }
    debug.extend_from_slice(b"< \r\n");
    info.insert("response_headers", Value::Array(lines));
}

/// `$headers[$name][] = $value`, in place.
pub(crate) fn push_header(headers: &mut PhpArray, name: Key, value: Value) {
    if let Some(Value::Array(values)) = headers.get_mut(&name) {
        let _ = values.push(value);
    } else {
        headers.insert(name, Value::Array(PhpArray::list([value])));
    }
}

/// `preg_match('#^HTTP/\d+(?:\.\d+)? (\d\d\d)(?: |$)#', $h)` on a line of
/// at least 11 bytes with `/` at offset 4.
pub(crate) fn status_code(h: &[u8]) -> Option<i64> {
    if h.len() < 11 {
        return None;
    }
    status_line_code(h)
}

/// `preg_match('#^HTTP/\d+(?:\.\d+)? (\d{3})(?: |$)#', $h)`, whatever the
/// line's length: `HTTP/2 307` has ten bytes.
pub(crate) fn status_line_code(h: &[u8]) -> Option<i64> {
    let rest = h.strip_prefix(b"HTTP/")?;
    let major = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    if major == 0 {
        return None;
    }
    let mut rest = &rest[major..];
    if let Some(minor) = rest.strip_prefix(b".") {
        let n = minor.iter().take_while(|b| b.is_ascii_digit()).count();
        if n > 0 {
            rest = &minor[n..];
        }
    }
    let rest = rest.strip_prefix(b" ")?;
    let code = rest.get(..3)?;
    if !code.iter().all(u8::is_ascii_digit) {
        return None;
    }
    match rest.get(3) {
        None | Some(b' ') => {}
        // `$` also matches before a final newline.
        Some(b'\n') if rest.len() == 4 => {}
        Some(_) => return None,
    }
    std::str::from_utf8(code).ok()?.parse().ok()
}

/// `ltrim($s)`.
pub(crate) fn trim_start(s: &[u8]) -> &[u8] {
    let n = s
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B'))
        .count();
    &s[n..]
}

/// `trim($s)`.
pub(crate) fn trim(s: &[u8]) -> &[u8] {
    let ws = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B');
    let start = s.iter().position(|b| !ws(b)).unwrap_or(s.len());
    let end = s.iter().rposition(|b| !ws(b)).map_or(start, |i| i + 1);
    &s[start..end]
}

/// A group of running responses: their client state and the responses by
/// id, in the order they were scheduled.
pub struct Group<R> {
    pub multi: Multi,
    pub responses: Vec<(i64, Arc<R>)>,
}

/// What a transport-level response class provides to the event loop.
pub trait TransportResponse: Send + Sync + Sized + 'static {
    /// The trait's state.
    fn core(&self) -> &Mutex<Core>;

    /// The response as a handle.
    fn handle(&self) -> Response;

    /// `$initializer($response)`: whether the response still waits for
    /// its headers.
    fn initializer(&self) -> bool;

    /// `schedule($response, $runningResponses)`: adds the response to its
    /// client's group.
    fn schedule(response: &Arc<Self>, running: &mut Vec<Group<Self>>) -> Result<()>;

    /// `perform($multi, $responses)`: all pending non-blocking work.
    fn perform(multi: &Multi, responses: &[(i64, Arc<Self>)]);

    /// `select($multi, $timeout)`: waits for network activity; `-1` when it
    /// cannot wait. `responses` are the group's responses, which give a
    /// response class its own client state.
    fn select(multi: &Multi, responses: &[(i64, Arc<Self>)], timeout: f64) -> i32;

    /// `close()`: closes the response and its network handles.
    fn close(&self);

    /// `getInfo('url')`.
    fn url(&self) -> Value {
        self.lock().info("url")
    }

    /// `getInfo('total_time')`.
    fn total_time(&self) -> f64 {
        php2rs_compatibility_tools::value::numeric::float_cast(&self.lock().info("total_time"))
    }

    /// The state, locked: never held while calling back into the loop.
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.core().lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What `CommonResponseTrait` needs from the class that uses it.
pub trait CommonResponse: Send + Sync + Sized + 'static {
    /// The response as a handle.
    fn handle(&self) -> Response;

    /// Whether `$initializer` is still set.
    fn has_initializer(&self) -> bool;

    /// `$this->initializer = null`.
    fn clear_initializer(&self);

    /// `($response->initializer)($response, -0.0)`.
    ///
    /// # Errors
    ///
    /// What the initializer throws.
    fn run_initializer(response: &Arc<Self>) -> Result<bool>;

    /// `self::stream([$response], $timeout)`.
    fn stream_one(response: &Arc<Self>, timeout: Option<f64>) -> ResponseStream;

    /// `$content`.
    fn content(&self) -> Option<Resource>;

    /// `$jsonData`.
    fn json_data(&self) -> Option<PhpArray>;

    /// `$this->jsonData = $data`.
    fn set_json_data(&self, data: PhpArray);

    /// `getInfo($name)`.
    fn info_value(&self, name: &str) -> Value;

    /// `$response->info['error'] = $message`.
    fn set_error(&self, message: PhpString);

    /// `close()`.
    fn close_response(&self);
}

impl<R: TransportResponse> CommonResponse for R {
    fn handle(&self) -> Response {
        TransportResponse::handle(self)
    }

    fn has_initializer(&self) -> bool {
        self.lock().initializer
    }

    fn clear_initializer(&self) {
        self.lock().initializer = false;
    }

    fn run_initializer(response: &Arc<Self>) -> Result<bool> {
        Ok(response.initializer())
    }

    fn stream_one(response: &Arc<Self>, timeout: Option<f64>) -> ResponseStream {
        Box::new(TransportStream::new(vec![Arc::clone(response)], timeout))
    }

    fn content(&self) -> Option<Resource> {
        self.lock().content.clone()
    }

    fn json_data(&self) -> Option<PhpArray> {
        self.lock().json_data.clone()
    }

    fn set_json_data(&self, data: PhpArray) {
        self.lock().json_data = Some(data);
    }

    fn info_value(&self, name: &str) -> Value {
        self.lock().info(name)
    }

    fn set_error(&self, message: PhpString) {
        self.lock().info.insert("error", Value::String(message));
    }

    fn close_response(&self) {
        self.close();
    }
}

/// Monotonic seconds, PHP's `hrtime(true) / 1E9`.
pub(crate) fn now() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// The event loop's position between two items.
enum Step {
    /// A new round over all groups.
    Round,
    /// Next response of the current group.
    Response,
    /// Draining the activity of one response.
    Drain(i64),
}

/// `TransportResponseTrait::stream($responses, $timeout)`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the local variables of the PHP generator"
)]
pub struct TransportStream<R: TransportResponse> {
    running: Vec<Group<R>>,
    timeout: Option<f64>,
    last_activity: Option<f64>,
    elapsed_timeout: f64,
    has_activity: bool,
    timeout_max: f64,
    timeout_min: f64,
    idle_time_max: f64,
    max_duration_expiry: f64,
    group: usize,
    keys: Vec<i64>,
    key: usize,
    step: Step,
    current: Option<Arc<R>>,
    last_chunk: Option<Chunk>,
    after_first: Option<Arc<R>>,
    pending: Option<Exception>,
    done: bool,
}

impl<R: TransportResponse> TransportStream<R> {
    /// The loop over `responses`. A `timeout` of `-0.0` or below means:
    /// count the time since the clients' last timeout (`initialize()`).
    pub fn new(responses: Vec<Arc<R>>, timeout: Option<f64>) -> Self {
        let mut running: Vec<Group<R>> = Vec::new();
        let mut pending = None;
        for response in responses {
            if let Err(e) = R::schedule(&response, &mut running) {
                pending = Some(e);
                break;
            }
        }

        let last_activity = now();
        let mut elapsed_timeout = 0.0_f64;
        let mut timeout = timeout;
        if let Some(t) = timeout
            && ((t == 0.0 && t.is_sign_negative()) || t < 0.0)
        {
            timeout = if t == 0.0 { None } else { Some(-t) };
            for group in &running {
                let last_timeout = group.multi.lock().last_timeout;
                if let Some(last) = last_timeout {
                    elapsed_timeout = elapsed_timeout.max(last_activity - last);
                }
            }
        }

        Self {
            running,
            timeout,
            last_activity: Some(last_activity),
            elapsed_timeout,
            has_activity: false,
            timeout_max: 0.0,
            timeout_min: f64::INFINITY,
            idle_time_max: 0.0,
            max_duration_expiry: f64::INFINITY,
            group: 0,
            keys: Vec::new(),
            key: 0,
            step: Step::Round,
            current: None,
            last_chunk: None,
            after_first: None,
            pending,
            done: false,
        }
    }

    fn fail(&mut self, error: Exception) -> Result<(Response, Chunk)> {
        self.done = true;
        Err(error)
    }

    fn start_group(&mut self) {
        let group = &self.running[self.group];
        R::perform(&group.multi, &group.responses);
        self.keys = group.responses.iter().map(|(id, _)| *id).collect();
        self.key = 0;
        self.step = Step::Response;
    }

    /// The end of a round: `None` when every response is done, else the
    /// next round starts, after waiting when nothing happened.
    fn end_round(&mut self) -> bool {
        if self.running.is_empty() {
            return false;
        }

        if self.has_activity {
            self.last_activity.get_or_insert_with(now);
            self.step = Step::Round;
            return true;
        }

        if let Some(group) = self.running.last() {
            let wait = self
                .timeout_min
                .min((self.timeout_max - self.idle_time_max).max(0.0))
                .min((self.max_duration_expiry - now()).max(0.0));
            if -1 == R::select(&group.multi, &group.responses, wait) {
                // usleep(min(500, 1E6 * $timeoutMin))
                let seconds = self.timeout_min.clamp(0.0, 0.0005);
                std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
            }
        }

        self.elapsed_timeout = now() - self.last_activity.unwrap_or_else(now);
        self.step = Step::Round;
        true
    }

    /// The time spent paused counts toward `max_duration`: when it ends
    /// for a response that was paused, after its error is pushed when that
    /// time is over.
    fn check_max_duration(multi: &Multi, j: i64, response: &Arc<R>) -> f64 {
        let max_duration = php2rs_compatibility_tools::value::numeric::float_cast(
            &response.lock().info("max_duration"),
        );
        if 0.0 >= max_duration {
            return f64::INFINITY;
        }
        let total_time = response.total_time();
        let expiry = {
            let mut core = response.lock();
            if 0.0 == core.max_duration_expiry {
                core.max_duration_expiry = now() + max_duration - total_time;
            }
            core.max_duration_expiry
        };
        if now() < expiry {
            return expiry;
        }
        let message = url_message("Max duration was reached for \"", &response.url());
        multi.push(j, Activity::End(Some(Exception::transport(message))));
        f64::INFINITY
    }

    /// Chooses the next response of the current group with activity.
    fn next_response(&mut self) {
        while self.key < self.keys.len() {
            let j = self.keys[self.key];
            self.key += 1;
            let group = &mut self.running[self.group];
            let Some(response) = group
                .responses
                .iter()
                .find(|(id, _)| *id == j)
                .map(|(_, r)| Arc::clone(r))
            else {
                continue;
            };
            let (response_timeout, pause_expiry) = {
                let core = response.lock();
                (core.timeout, core.pause_expiry())
            };
            self.timeout_max = self
                .timeout
                .unwrap_or_else(|| self.timeout_max.max(response_timeout));
            self.timeout_min = self.timeout_min.min(response_timeout).min(1.0);
            self.last_chunk = None;

            if 0.0 != pause_expiry && group.multi.lock().open_handles.contains(&j) {
                self.max_duration_expiry = self.max_duration_expiry.min(Self::check_max_duration(
                    &group.multi,
                    j,
                    &response,
                ));
            }
            let idle_time = if self.timeout.is_none() && 0.0 != pause_expiry {
                self.elapsed_timeout.min(now() - pause_expiry)
            } else {
                self.elapsed_timeout
            };

            let mut multi = group.multi.lock();
            if multi.handles_activity.contains_key(&j) {
                multi.last_timeout = None;
                self.elapsed_timeout = 0.0;
            } else if !multi.open_handles.contains(&j) {
                drop(multi);
                self.has_activity = true;
                group.responses.retain(|(id, _)| *id != j);
                continue;
            } else if idle_time >= self.timeout_max {
                let url = response.url();
                let offset = {
                    let mut core = response.lock();
                    core.did_timeout = true;
                    core.offset
                };
                let message = idle_timeout_message(&url);
                multi.handles_activity.insert(
                    j,
                    [Activity::Chunk(Arc::new(ErrorChunk::timeout(
                        offset, message,
                    )))]
                    .into(),
                );
                if multi.last_timeout.is_none() {
                    multi.last_timeout = self.last_activity;
                }
                self.elapsed_timeout = self.timeout_max;
            } else {
                self.idle_time_max = self.idle_time_max.max(idle_time);
                continue;
            }
            drop(multi);

            self.last_activity = None;
            self.has_activity = true;
            self.current = Some(response);
            self.step = Step::Drain(j);
            return;
        }

        // The group is done for this round.
        if self.running[self.group].responses.is_empty() {
            self.has_activity = true;
            self.running.remove(self.group);
        } else {
            self.group += 1;
        }
        if self.group < self.running.len() {
            self.start_group();
        } else {
            self.step = Step::Round;
            self.group = usize::MAX;
        }
    }

    /// The next item of response `j`'s activity list, as a chunk; `None`
    /// when the list is empty.
    fn drain(&mut self, j: i64, response: &Arc<R>) -> Option<Result<Chunk>> {
        let multi = self.running[self.group].multi.clone();
        loop {
            let activity = multi
                .lock()
                .handles_activity
                .get_mut(&j)
                .and_then(std::collections::VecDeque::pop_front)?;

            match activity {
                Activity::Data(data) => {
                    let decoded = response.lock().inflate.add(&data);
                    let Some(data) = decoded else {
                        let url = response.url();
                        let message = [
                            b"Error while processing content unencoding for \"".as_slice(),
                            url.to_php_string().unwrap_or_default().as_bytes(),
                            b"\".",
                        ]
                        .concat();
                        fail(&multi, j, message);
                        continue;
                    };
                    let (offset, content) = {
                        let core = response.lock();
                        (core.offset, core.content.clone())
                    };
                    if !data.is_empty()
                        && let Some(content) = content
                        && stream::fwrite(&content, &data).ok().flatten()
                            != i64::try_from(data.len()).ok()
                    {
                        let message = format!(
                            "Failed writing {} bytes to the response buffer.",
                            data.len()
                        );
                        fail(&multi, j, message);
                        continue;
                    }
                    response.lock().offset += i64::try_from(data.len()).unwrap_or(i64::MAX);
                    return Some(Ok(Arc::new(DataChunk::new(offset, data))));
                }
                Activity::End(error) => {
                    self.running[self.group]
                        .responses
                        .retain(|(id, _)| *id != j);
                    multi.lock().handles_activity.remove(&j);
                    response.close();

                    let chunk: Chunk = if let Some(e) = error {
                        let offset = {
                            let mut core = response.lock();
                            core.info
                                .insert("error", Value::String(e.message().clone()));
                            core.offset
                        };
                        if e.is_error() {
                            return Some(Err(e));
                        }
                        Arc::new(ErrorChunk::error(offset, e))
                    } else {
                        let mut core = response.lock();
                        if core.offset == 0 && core.content.is_none() {
                            core.content = stream::fopen(b"php://memory", b"w+").ok().flatten();
                        }
                        if core.info("trailers").is_null() {
                            let trailers = core.trailers.clone();
                            core.info.insert("trailers", Value::Array(trailers));
                        }
                        Arc::new(DataChunk::last(core.offset))
                    };
                    self.last_chunk = Some(Arc::clone(&chunk));
                    return Some(Ok(chunk));
                }
                Activity::Chunk(chunk) => {
                    if chunk.as_any().is::<ErrorChunk>() {
                        self.running[self.group]
                            .responses
                            .retain(|(id, _)| *id != j);
                        let activity = &mut multi.lock().handles_activity;
                        if activity
                            .get(&j)
                            .is_some_and(std::collections::VecDeque::is_empty)
                        {
                            activity.remove(&j);
                        }
                    } else if chunk.is_first().unwrap_or(false) {
                        if let Err(e) = Self::on_headers(response) {
                            response.close();
                            multi
                                .lock()
                                .handles_activity
                                .insert(j, [Activity::End(Some(e))].into());
                        }
                        self.after_first = Some(Arc::clone(response));
                    }
                    self.last_chunk = Some(Arc::clone(&chunk));
                    return Some(Ok(chunk));
                }
            }
        }
    }

    /// What PHP does on a `FirstChunk` before yielding it: the `buffer`
    /// closure decides where the body goes.
    fn on_headers(response: &Arc<R>) -> Result<()> {
        let (should_buffer, headers) = {
            let mut core = response.lock();
            let gzip = matches!(
                core.headers.get(&Key::from("content-encoding")),
                Some(Value::Array(values))
                    if values.values().next().and_then(Value::as_string).is_some_and(|v| {
                        [b"gzip".as_slice(), b"x-gzip"]
                            .iter()
                            .any(|name| v.as_bytes().eq_ignore_ascii_case(name))
                    })
            );
            core.inflate = if matches!(core.inflate, Inflate::Allowed) && gzip {
                Inflate::Gzip(Box::new(flate2::write::GzDecoder::new(Vec::new())))
            } else {
                Inflate::Off
            };
            (core.should_buffer.clone(), core.headers.clone())
        };
        let mut result = Ok(());
        let should_buffer = if callback::is_callable(&should_buffer) {
            match callback::call(&should_buffer, &[Value::Array(headers)]) {
                Ok(value) => {
                    let error = response.lock().error();
                    if let Some(error) = error {
                        result = Err(Exception::transport(error));
                    }
                    value
                }
                Err(e) => {
                    result = Err(e);
                    should_buffer
                }
            }
        } else {
            should_buffer
        };

        let mut core = response.lock();
        match &should_buffer {
            Value::Bool(true) => {
                core.content = stream::fopen(b"php://temp", b"w+").ok().flatten();
            }
            Value::Resource(resource) => core.content = Some(resource.clone()),
            _ => {}
        }
        core.should_buffer = Value::Null;
        result
    }
}

/// `sprintf('Idle timeout reached for "%s".', $url)`.
pub fn idle_timeout_message(url: &Value) -> PhpString {
    url_message("Idle timeout reached for \"", url)
}

/// `sprintf('Connection closed before the end of the response headers for
/// "%s".', $url)`.
pub fn connection_closed(url: &Value) -> Exception {
    Exception::transport(url_message(
        "Connection closed before the end of the response headers for \"",
        url,
    ))
}

/// A message that ends with a quoted URL.
fn url_message(start: &str, url: &Value) -> PhpString {
    let url = url.to_php_string().unwrap_or_default();
    [start.as_bytes(), url.as_bytes(), b"\"."].concat().into()
}

impl<R: TransportResponse> Iterator for TransportStream<R> {
    type Item = Result<(Response, Chunk)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        if let Some(error) = self.pending.take() {
            return Some(self.fail(error));
        }

        if let Some(response) = self.after_first.take() {
            let check = {
                let core = response.lock();
                core.initializer && core.error().is_none()
            };
            // Ensure the HTTP status code is always checked
            if check && let Err(e) = get_headers(&response, true) {
                return Some(self.fail(e));
            }
        }

        loop {
            match self.step {
                Step::Round => {
                    if self.group == usize::MAX && !self.end_round() {
                        self.done = true;
                        return None;
                    }
                    if self.running.is_empty() {
                        self.done = true;
                        return None;
                    }
                    self.has_activity = false;
                    self.timeout_max = 0.0;
                    self.timeout_min = self.timeout.unwrap_or(f64::INFINITY);
                    self.idle_time_max = 0.0;
                    self.max_duration_expiry = f64::INFINITY;
                    self.group = 0;
                    self.start_group();
                }
                Step::Response => self.next_response(),
                Step::Drain(j) => {
                    let Some(response) = self.current.clone() else {
                        self.step = Step::Response;
                        continue;
                    };
                    match self.drain(j, &response) {
                        Some(Ok(chunk)) => return Some(Ok((response.handle(), chunk))),
                        Some(Err(e)) => return Some(self.fail(e)),
                        None => {
                            self.running[self.group]
                                .multi
                                .lock()
                                .handles_activity
                                .remove(&j);
                            self.current = None;
                            self.step = Step::Response;

                            if let Some(chunk) = self.last_chunk.take()
                                && let Some(error) = chunk.as_any().downcast_ref::<ErrorChunk>()
                                && !error.did_throw(None)
                            {
                                // Ensure transport exceptions are always thrown
                                error.did_throw(Some(true));
                                return Some(self.fail(error.exception()));
                            }
                        }
                    }
                }
            }
        }
    }
}

// CommonResponseTrait and the public methods of TransportResponseTrait.

/// `initialize($response)`: runs the loop until the headers arrived.
///
/// # Errors
///
/// The response's error, or what the loop throws (kept as the error).
pub fn initialize<R: CommonResponse>(response: &Arc<R>) -> Result<()> {
    if let Some(error) = error_of(&response.info_value("error")) {
        return Err(Exception::transport(error));
    }

    let result: Result<()> = (|| {
        if R::run_initializer(response)? {
            for item in R::stream_one(response, Some(-0.0)) {
                let (_, chunk) = item?;
                if chunk.is_first()? {
                    break;
                }
            }
        }
        Ok(())
    })();

    if let Err(e) = result {
        // Persist timeouts thrown during initialization
        response.set_error(e.message().clone());
        response.close_response();
        return Err(e);
    }

    response.clear_initializer();
    Ok(())
}

/// An info `error` that is set.
fn error_of(value: &Value) -> Option<PhpString> {
    match value {
        Value::Null => None,
        other => Some(other.to_php_string().unwrap_or_default()),
    }
}

/// `getStatusCode()`.
///
/// # Errors
///
/// What `initialize()` throws.
pub fn get_status_code<R: TransportResponse>(response: &Arc<R>) -> Result<i64> {
    if response.lock().initializer {
        initialize(response)?;
    }
    Ok(response.lock().http_code())
}

/// `getHeaders($throw)`.
///
/// # Errors
///
/// What `initialize()` throws, or an HTTP exception.
pub fn get_headers<R: TransportResponse>(response: &Arc<R>, throw: bool) -> Result<PhpArray> {
    if response.lock().initializer {
        initialize(response)?;
    }
    if throw {
        check_status_code(response)?;
    }
    Ok(response.lock().headers.clone())
}

/// `checkStatusCode()`: an HTTP exception for a 3xx, 4xx or 5xx status.
///
/// # Errors
///
/// The `RedirectionException`, `ClientException` or `ServerException`.
pub fn check_status_code<R: CommonResponse>(response: &Arc<R>) -> Result<()> {
    let code =
        php2rs_compatibility_tools::value::numeric::int_cast(&response.info_value("http_code"));
    if 300 > code {
        return Ok(());
    }
    let kind = if 500 <= code {
        Kind::Server
    } else if 400 <= code {
        Kind::Client
    } else {
        Kind::Redirection
    };
    let error_body = || get_error_body(response);
    Err(Exception::http(kind, response.handle(), Some(&error_body)))
}

/// `getErrorBody()`: the first 32 KiB of the body; the rest is still read,
/// and read errors are ignored.
fn get_error_body<R: CommonResponse>(response: &Arc<R>) -> Vec<u8> {
    const MAX: usize = 32768;
    let mut body = Vec::new();
    for item in R::stream_one(response, None) {
        let Ok((_, chunk)) = item else {
            break;
        };
        if !chunk.is_last().unwrap_or(true)
            && MAX > body.len()
            && let Ok(content) = chunk.get_content()
        {
            let take = content.as_bytes().len().min(MAX - body.len());
            body.extend_from_slice(&content.as_bytes()[..take]);
        }
    }
    body
}

/// `getContent($throw)`.
///
/// # Errors
///
/// What `initialize()` and the loop throw, an HTTP exception, or a
/// `TransportException` when the body was read once without a buffer.
pub fn get_content<R: CommonResponse>(response: &Arc<R>, throw: bool) -> Result<PhpString> {
    if response.has_initializer() {
        initialize(response)?;
    }
    if throw {
        check_status_code(response)?;
    }

    let was_canceled = response.info_value("canceled").is_truthy();
    let is_buffered = response.content().is_some();
    let mut content: Option<Vec<u8>> = None;
    let mut is_last = false;

    for item in R::stream_one(response, None) {
        let (_, chunk) = item?;
        is_last = chunk.is_last()?;
        // Otherwise, chunks are buffered in $this->content already
        if !is_buffered && !is_last {
            content
                .get_or_insert_default()
                .extend_from_slice(chunk.get_content()?.as_bytes());
        }
    }

    // The stream drops responses that are canceled while it runs, e.g. from the "on_progress" callback
    if !is_last && !was_canceled && response.info_value("canceled").is_truthy() {
        let error = error_of(&response.info_value("error")).unwrap_or_default();
        return Err(Exception::transport(error));
    }

    if let Some(content) = content {
        return Ok(content.into());
    }

    if response.content().is_none() {
        return Err(Exception::transport(
            "Cannot get the content of the response twice: buffering is disabled.",
        ));
    }

    let Some(content) = response.content() else {
        return Ok(PhpString::default());
    };
    stream::rewind(&content)?;
    Ok(stream::stream_get_contents(&content, None, -1)?.unwrap_or_default())
}

/// `toArray($throw)`.
///
/// # Errors
///
/// What `getContent()` throws, or a `JsonException`.
pub fn to_array<R: CommonResponse>(response: &Arc<R>, throw: bool) -> Result<PhpArray> {
    let content = get_content(response, throw)?;
    if content.as_bytes().is_empty() {
        return Err(Exception::json("Response body is empty.", 0));
    }

    if let Some(data) = response.json_data() {
        return Ok(data);
    }

    // The native client keeps the parts of the address in its own `info`.
    let url = response.handle().get_info(Some("url"));
    let url = url.to_php_string().unwrap_or_default();
    let decoded = match php2rs_compatibility_tools::value::json::decode_assoc(
        content.as_bytes(),
        512,
        true,
    ) {
        Ok(decoded) => decoded,
        Err(e) => {
            let message = [e.message().as_bytes(), b" for \"", url.as_bytes(), b"\"."].concat();
            return Err(Exception::json(message, e.code()));
        }
    };

    let Value::Array(decoded) = decoded else {
        let message = [
            b"JSON content was expected to decode to an array, \"",
            decoded.debug_type().as_bytes(),
            b"\" returned for \"",
            url.as_bytes(),
            b"\".",
        ]
        .concat();
        return Err(Exception::json(message, 0));
    };

    if response.content().is_some() {
        // Option "buffer" is true
        response.set_json_data(decoded.clone());
    }
    Ok(decoded)
}

/// `toStream($throw)` of `CommonResponseTrait`: the body as a PHP stream,
/// reading the response's buffer when it has one.
///
/// # Errors
///
/// With `throw`, what `getHeaders(true)` throws.
pub fn to_stream<R: TransportResponse + ResponseInterface>(
    response: &Arc<R>,
    throw: bool,
) -> Result<ResponseResource> {
    if throw {
        // Ensure headers arrived
        get_headers(response, throw)?;
    }

    let streamed = Arc::clone(response);
    let mut stream = StreamWrapper::open(
        Arc::clone(response) as Response,
        Box::new(move |timeout| {
            Box::new(TransportStream::new(vec![Arc::clone(&streamed)], timeout))
        }),
    );
    let bound = Arc::clone(response);
    stream
        .wrapper_mut()
        .bind_handles(Box::new(move || bound.lock().content.clone()));

    Ok(stream)
}

/// `cancel()` of `TransportResponseTrait`.
pub fn cancel<R: TransportResponse>(response: &R) {
    {
        let mut core = response.lock();
        core.info.insert("canceled", Value::Bool(true));
        core.info
            .insert("error", Value::from("Response has been canceled."));
    }
    response.close();
}

/// `getInfo($type)`.
pub fn get_info(core: &Core, info_type: Option<&str>) -> Value {
    match info_type {
        Some(name) => core.info(name),
        None => Value::Array(core.info.clone()),
    }
}

/// `doDestruct()`: what PHP does when the last reference goes away; Rust
/// cannot throw from a destructor, so a client calls it where PHP's
/// destructor would run, and gets the error instead.
///
/// # Errors
///
/// What `initialize()` throws, or an HTTP exception.
pub fn do_destruct<R: TransportResponse>(response: &Arc<R>) -> Result<()> {
    let check = {
        let mut core = response.lock();
        core.should_buffer = Value::Bool(true);
        core.initializer && core.error().is_none() && !core.did_timeout
    };
    if check {
        initialize(response)?;
        check_status_code(response)?;
    }
    Ok(())
}

/// The only activity of the handle is a `TransportException` from here on.
fn fail(multi: &Multi, id: i64, message: impl Into<PhpString>) {
    let error = Activity::End(Some(Exception::transport(message)));
    multi.lock().handles_activity.insert(id, [error].into());
}

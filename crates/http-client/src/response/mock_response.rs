//! Port of Symfony\Component\HttpClient\Response\MockResponse.php: a
//! test-friendly response, and the response `MockHttpClient` returns for
//! it.
//!
//! The body is a string, or a list or iterator of pieces: an empty piece
//! simulates an idle timeout, an error piece (PHP's yielded or thrown
//! exception) ends the body with that error. All mock responses share one
//! client state, as PHP's static `$mainMulti`.
//!
//! Upstream: symfony/http-client Response/MockResponse.php

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock, stream};

use crate::callback;
use crate::chunk::{DataChunk, ErrorChunk};
use crate::contracts::{Response, ResponseInterface};
use crate::exception::{Exception, Result};
use crate::http_client_trait::{self, BodyCallback};
use crate::internal::client_state::{Activity, Multi};
use crate::response::stream_wrapper::ResponseResource;
use crate::response::transport::{self, Core, Group, TransportResponse, TransportStream};

/// One piece of an iterable mock body: bytes, or the exception the
/// iterable yields or throws.
pub type BodyPiece = Result<Vec<u8>>;

/// The body of a [`MockResponse`], as given.
pub enum MockBody {
    /// A string.
    Text(Vec<u8>),
    /// A list of pieces. A mock with a string or a list can answer several
    /// requests.
    List(Vec<Vec<u8>>),
    /// An iterator of pieces, read once.
    Pieces(Box<dyn Iterator<Item = BodyPiece> + Send>),
}

impl MockBody {
    /// A list of string pieces.
    pub fn pieces<I, T>(pieces: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<Vec<u8>>,
    {
        Self::List(pieces.into_iter().map(Into::into).collect())
    }

    /// An iterator of pieces, errors included.
    pub fn iter(pieces: impl Iterator<Item = BodyPiece> + Send + 'static) -> Self {
        Self::Pieces(Box::new(pieces))
    }
}

impl From<&str> for MockBody {
    fn from(text: &str) -> Self {
        Self::Text(text.as_bytes().to_vec())
    }
}

impl From<String> for MockBody {
    fn from(text: String) -> Self {
        Self::Text(text.into_bytes())
    }
}

impl From<Vec<u8>> for MockBody {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Text(bytes)
    }
}

impl From<&[u8]> for MockBody {
    fn from(bytes: &[u8]) -> Self {
        Self::Text(bytes.to_vec())
    }
}

/// An entry of an issued response's body queue (PHP's `$body` array).
enum Queued {
    /// The request still to be answered: its options and the mock.
    Request(PhpArray, Response),
    /// Body bytes.
    Data(Vec<u8>),
    /// A simulated idle timeout.
    Timeout(Arc<ErrorChunk>),
    /// The exception the body ended with.
    Throw(Exception),
}

/// `$body`.
enum Body {
    /// The body of a mock that was not issued.
    Given(Option<MockBody>),
    /// The queue of an issued response.
    Queue(VecDeque<Queued>),
    /// `null`: canceled.
    Canceled,
}

struct Fields {
    body: Body,
    request_options: PhpArray,
    request_url: Option<PhpString>,
    request_method: Option<String>,
}

/// `MockResponse`.
pub struct MockResponse {
    this: Weak<Self>,
    core: Mutex<Core>,
    fields: Mutex<Fields>,
}

static ID_SEQUENCE: AtomicI64 = AtomicI64::new(0);

/// `self::$mainMulti`.
fn main_multi() -> &'static Multi {
    static MAIN_MULTI: OnceLock<Multi> = OnceLock::new();
    MAIN_MULTI.get_or_init(Multi::new)
}

const CHUNK_SIZE: usize = 16372;

impl MockResponse {
    fn alloc(core: Core, body: Body) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            core: Mutex::new(core),
            fields: Mutex::new(Fields {
                body,
                request_options: PhpArray::new(),
                request_url: None,
                request_method: None,
            }),
        })
    }

    /// `new MockResponse($body, $info)`. `response_headers` in `info` may
    /// be lines or values by name.
    pub fn new(body: impl Into<MockBody>, info: PhpArray) -> Arc<Self> {
        let mut core = Core::default();
        let response_headers = info.get(&Key::from("response_headers")).cloned();
        let mut merged = info;
        let mut defaults = PhpArray::new();
        defaults.insert("http_code", Value::Int(200));
        merged.union(&defaults);
        merged.union(&core.info);
        core.info = merged;

        if let Some(headers) = response_headers {
            let mut lines: Vec<Vec<u8>> = Vec::new();
            if let Value::Array(headers) = headers {
                for (k, v) in headers.iter() {
                    let values = match v {
                        Value::Array(values) => values.values().cloned().collect(),
                        Value::Null => Vec::new(),
                        other => vec![other.clone()],
                    };
                    for v in values {
                        let v = v.to_php_string().unwrap_or_default();
                        let mut line = match k {
                            Key::Str(name) => [name.as_bytes(), b": "].concat(),
                            Key::Int(_) => Vec::new(),
                        };
                        line.extend_from_slice(v.as_bytes());
                        lines.push(line);
                    }
                }
            }
            core.info
                .insert("response_headers", Value::Array(PhpArray::new()));
            let Core { info, headers, .. } = &mut core;
            transport::add_response_headers(&lines, info, headers);
        }

        Self::alloc(core, Body::Given(Some(body.into())))
    }

    /// `MockResponse::fromFile($path, $info)`.
    ///
    /// # Errors
    ///
    /// PHP's `\InvalidArgumentException` when the file does not exist.
    pub fn from_file(path: &[u8], info: PhpArray) -> Result<Arc<Self>> {
        let not_found = || {
            Exception::other(
                "InvalidArgumentException",
                [b"File not found: \"", path, b"\"."].concat(),
            )
        };
        let file = php2rs_compatibility_tools::value::path::to_path(path).filter(|f| f.is_file());
        let body = file
            .and_then(|f| std::fs::read(f).ok())
            .ok_or_else(not_found)?;
        Ok(Self::new(body, info))
    }

    /// `__destruct()`, then what freeing the response does in PHP: an
    /// idle-timeout `ErrorChunk` still in its body that nobody read throws
    /// from its own destructor.
    ///
    /// # Errors
    ///
    /// What `doDestruct()` throws, or the unread idle timeout.
    pub fn destruct(self: &Arc<Self>) -> Result<()> {
        transport::do_destruct(self)?;

        let body = std::mem::replace(&mut self.fields().body, Body::Queue(VecDeque::new()));
        if let Body::Queue(queue) = body {
            for queued in queue {
                if let Queued::Timeout(chunk) = queued
                    && !chunk.did_throw(None)
                {
                    chunk.did_throw(Some(true));
                    return Err(chunk.exception());
                }
            }
        }
        Ok(())
    }

    fn fields(&self) -> MutexGuard<'_, Fields> {
        self.fields.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn arc(&self) -> Arc<Self> {
        // A response is only reached through its handle.
        self.this
            .upgrade()
            .unwrap_or_else(|| Self::alloc(Core::default(), Body::Canceled))
    }

    /// `getRequestOptions()`.
    pub fn get_request_options(&self) -> PhpArray {
        self.fields().request_options.clone()
    }

    /// `getRequestUrl()`.
    pub fn get_request_url(&self) -> Option<PhpString> {
        self.fields().request_url.clone()
    }

    /// `getRequestMethod()`.
    pub fn get_request_method(&self) -> Option<String> {
        self.fields().request_method.clone()
    }

    /// `MockResponse::fromRequest($method, $url, $options, $mock)`: the
    /// response `MockHttpClient` returns for the mock `mock`.
    ///
    /// # Errors
    ///
    /// What the `on_progress` or `body` callbacks throw, or a
    /// `TransportException` for a body callback that returns no string.
    pub fn from_request(
        method: &str,
        url: &[u8],
        options: PhpArray,
        mock: Response,
    ) -> Result<Arc<Self>> {
        let response = Self::alloc(Core::default(), Body::Queue(VecDeque::new()));
        {
            let mut core = response.lock();
            core.id = Some(ID_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1);
            core.should_buffer = options
                .get(&Key::from("buffer"))
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(Value::Bool(true));
            core.initializer = true;
            let info = &mut core.info;
            info.insert("redirect_count", Value::Int(0));
            info.insert("redirect_url", Value::Null);
            info.insert("start_time", Value::Float(clock::microtime()));
            info.insert("http_method", Value::from(method));
            info.insert("http_code", Value::Int(0));
            for name in ["user_data", "max_duration", "max_connect_duration"] {
                info.insert(name, option(&options, name));
            }
            info.insert("url", Value::String(url.into()));
            info.insert("original_url", Value::String(url.into()));
        }
        response.fields().request_options = options.clone();

        if let Some(mock) = Arc::clone(&mock).into_any().downcast_ref::<Self>() {
            let mut fields = mock.fields();
            fields.request_options = options.clone();
            fields.request_method = Some(method.to_owned());
            fields.request_url = Some(url.into());
        }

        Self::write_request(&response, &options, &mock)?;
        if let Body::Queue(queue) = &mut response.fields().body {
            queue.push_back(Queued::Request(options, mock));
        }

        Ok(response)
    }

    /// `writeRequest()`: simulates sending the request.
    fn write_request(response: &Arc<Self>, options: &PhpArray, mock: &Response) -> Result<()> {
        let on_progress = option(options, "on_progress");
        {
            let mut core = response.lock();
            if let Value::Array(info) = mock.get_info(None) {
                core.info.union(&info);
            }
            let start_time = mock.get_info(Some("start_time"));
            if !start_time.is_null() {
                core.info.insert("start_time", start_time);
            }

            // simulate "size_upload" if it is set
            if is_set(&core.info, "size_upload") {
                core.info.insert("size_upload", Value::Float(0.0));
            }

            // simulate "total_time" if it is not set
            if !is_set(&core.info, "total_time") {
                let elapsed = clock::microtime() - float(&core.info("start_time"));
                core.info.insert("total_time", Value::Float(elapsed));
            }
        }

        // "notify" DNS resolution
        progress(&on_progress, 0, 0, response)?;

        // consume the request body
        match option(options, "body") {
            Value::Resource(body) => {
                let data = stream::stream_get_contents(&body, None, -1)?.unwrap_or_default();
                add_upload(response, data.as_bytes().len());
            }
            Value::Object(object) if callback::is_callable(&Value::Object(object.clone())) => {
                loop {
                    let data = if let Some(body) = object.downcast_ref::<BodyCallback>() {
                        body.read(CHUNK_SIZE)?
                    } else {
                        match callback::call(&Value::Object(object.clone()), &[Value::Int(16372)])?
                        {
                            Value::String(data) => data.as_bytes().to_vec(),
                            other => {
                                return Err(Exception::transport(format!(
                                    "Return value of the \"body\" option callback must be string, \"{}\" returned.",
                                    other.debug_type()
                                )));
                            }
                        }
                    };
                    if data.is_empty() {
                        break;
                    }

                    // "notify" upload progress
                    add_upload(response, data.len());
                    progress(&on_progress, 0, 0, response)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `readResponse()`: simulates reading the response.
    #[expect(
        clippy::too_many_lines,
        reason = "one PHP method (readResponse), kept whole to follow upstream"
    )]
    fn read_response(
        response: &Arc<Self>,
        options: &PhpArray,
        mock: &Response,
        offset: &mut i64,
    ) -> Result<()> {
        let on_progress = option(options, "on_progress");

        // populate info related to headers
        let info = match mock.get_info(None) {
            Value::Array(info) => info,
            _ => PhpArray::new(),
        };
        let mut status = php2rs_compatibility_tools::value::numeric::int_cast(
            info.get(&Key::from("http_code")).unwrap_or(&Value::Null),
        );
        if status == 0 {
            status = mock.get_status_code()?;
        }
        if status == 0 {
            status = 200;
        }
        let dl_size = {
            let mut core = response.lock();
            core.info.insert("http_code", Value::Int(status));
            let lines: Vec<Vec<u8>> = match info.get(&Key::from("response_headers")) {
                Some(Value::Array(lines)) => lines
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|l| l.as_bytes().to_vec())
                    .collect(),
                _ => Vec::new(),
            };
            let Core {
                info: core_info,
                headers,
                ..
            } = &mut *core;
            transport::add_response_headers(&lines, core_info, headers);
            let dl_size = download_size(&core);

            let mut merged = PhpArray::new();
            for name in [
                "start_time",
                "user_data",
                "max_duration",
                "max_connect_duration",
                "http_code",
            ] {
                merged.insert(name, core.info(name));
            }
            merged.union(&info);
            merged.union(&core.info);
            // Trailers arrive after the body: they are held until the response completes
            core.trailers = match merged.remove(&Key::from("trailers")) {
                Some(Value::Array(trailers)) => trailers,
                _ => PhpArray::new(),
            };
            core.info = merged;
            dl_size
        };

        let error = response.lock().error();
        if let Some(error) = error {
            return Err(Exception::transport(error));
        }

        if !info.contains_key(&Key::from("redirect_url")) && (300..400).contains(&status) {
            let mut core = response.lock();
            if let Some(url) = redirect_url(&core) {
                core.info.insert("redirect_url", Value::String(url.into()));
            }
        }

        set_total_time(response);

        // "notify" headers arrival
        progress(&on_progress, 0, dl_size, response)?;

        // cast response body to activity list
        let given = Arc::clone(mock)
            .into_any()
            .downcast_ref::<Self>()
            .map(|mock| match &mut mock.fields().body {
                Body::Given(Some(MockBody::Text(text))) => Some(MockBody::Text(text.clone())),
                Body::Given(Some(MockBody::List(pieces))) => {
                    Some(MockBody::iter(pieces.clone().into_iter().map(Ok)))
                }
                Body::Given(body) => body.take(),
                _ => None,
            });
        let body = match given {
            Some(body) => body,
            None => Some(MockBody::Text(mock.get_content(false)?.as_bytes().to_vec())),
        };

        let mut queue: Vec<Queued> = Vec::new();
        match body {
            Some(MockBody::Pieces(pieces)) => {
                let url = response.lock().info("url");
                for piece in pieces {
                    match piece {
                        Err(e) => {
                            queue.push(Queued::Throw(e));
                            break;
                        }
                        Ok(piece) if piece.is_empty() => {
                            // simulate an idle timeout
                            let message = transport::idle_timeout_message(&url);
                            queue.push(Queued::Timeout(Arc::new(ErrorChunk::timeout(
                                *offset, message,
                            ))));
                        }
                        Ok(piece) => {
                            *offset += i64::try_from(piece.len()).unwrap_or(i64::MAX);
                            queue.push(Queued::Data(piece));
                            // "notify" download progress
                            if let Err(e) = progress(&on_progress, *offset, dl_size, response) {
                                queue.push(Queued::Throw(e));
                                break;
                            }
                        }
                    }
                }
            }
            Some(MockBody::Text(text)) if !text.is_empty() => {
                *offset = i64::try_from(text.len()).unwrap_or(i64::MAX);
                queue.push(Queued::Data(text));
            }
            _ => {}
        }
        if let Body::Queue(body) = &mut response.fields().body {
            body.extend(queue);
        }

        set_total_time(response);

        // "notify" completion
        progress(&on_progress, *offset, dl_size, response)?;

        if dl_size != 0 && *offset != dl_size {
            return Err(Exception::transport(format!(
                "Transfer closed with {} bytes remaining to read.",
                dl_size - *offset
            )));
        }
        Ok(())
    }

    /// `MockResponse::stream($responses, $timeout)`.
    pub fn stream(responses: Vec<Arc<Self>>, timeout: Option<f64>) -> TransportStream<Self> {
        TransportStream::new(responses, timeout)
    }
}

/// `$options[$name] ?? null`.
fn option(options: &PhpArray, name: &str) -> Value {
    options.get(&Key::from(name)).cloned().unwrap_or_default()
}

fn is_set(array: &PhpArray, name: &str) -> bool {
    array.get(&Key::from(name)).is_some_and(|v| !v.is_null())
}

fn float(value: &Value) -> f64 {
    php2rs_compatibility_tools::value::numeric::float_cast(value)
}

fn add_upload(response: &MockResponse, n: usize) {
    let mut core = response.lock();
    if is_set(&core.info, "size_upload") {
        #[expect(clippy::cast_precision_loss, reason = "PHP adds an int to a float")]
        let size = float(&core.info("size_upload")) + n as f64;
        core.info.insert("size_upload", Value::Float(size));
    }
}

/// The first `Location` header, resolved against the URL of the response.
fn redirect_url(core: &Core) -> Option<Vec<u8>> {
    let Some(Value::Array(locations)) = core.headers.get(&Key::from("location")) else {
        return None;
    };
    let location = locations.values().next()?.to_php_string()?;
    let url = core.info("url").to_php_string()?;
    let parse = |url: &[u8]| http_client_trait::parse_url(url, &PhpArray::new(), None);
    // Like the transports, ignore locations that are not valid URLs
    let location = parse(location.as_bytes()).ok()?;
    let base = parse(url.as_bytes()).ok()?;
    http_client_trait::resolve_url(location, Some(&base), &PhpArray::new())
        .ok()
        .map(|url| url.implode())
}

fn set_total_time(response: &MockResponse) {
    let mut core = response.lock();
    if !is_set(&core.info, "total_time") {
        let elapsed = clock::microtime() - float(&core.info("start_time"));
        core.info.insert("total_time", Value::Float(elapsed));
    }
}

/// `$onProgress($dlNow, $dlSize, $info)`.
fn progress(on_progress: &Value, dl_now: i64, dl_size: i64, response: &MockResponse) -> Result<()> {
    if on_progress.is_null() {
        return Ok(());
    }
    let info = Value::Array(response.lock().info.clone());
    callback::call(
        on_progress,
        &[Value::Int(dl_now), Value::Int(dl_size), info],
    )
    .map(drop)
}

/// The expected body size: 0 for an encoded body, a `HEAD` request or a
/// 204 or 304 status, else `Content-Length`.
fn download_size(core: &Core) -> i64 {
    let no_body = core.headers.contains_key(&Key::from("content-encoding"))
        || core.info("http_method").identical(&Value::from("HEAD"))
        || matches!(core.info("http_code"), Value::Int(204 | 304));
    if no_body {
        return 0;
    }
    match core.headers.get(&Key::from("content-length")) {
        Some(Value::Array(values)) => values
            .values()
            .next()
            .map_or(0, php2rs_compatibility_tools::value::numeric::int_cast),
        _ => 0,
    }
}

impl TransportResponse for MockResponse {
    fn core(&self) -> &Mutex<Core> {
        &self.core
    }

    fn handle(&self) -> Response {
        self.arc()
    }

    fn initializer(&self) -> bool {
        matches!(&self.fields().body, Body::Queue(queue) if matches!(queue.front(), Some(Queued::Request(..))))
    }

    fn schedule(response: &Arc<Self>, running: &mut Vec<Group<Self>>) -> Result<()> {
        let Some(id) = response.lock().id else {
            return Err(Exception::invalid_argument(
                "MockResponse instances must be issued by MockHttpClient before processing.",
            ));
        };
        let multi = main_multi();
        if running.is_empty() {
            running.push(Group {
                multi: multi.clone(),
                responses: Vec::new(),
            });
        }
        let group = &mut running[0];
        if let Some(entry) = group.responses.iter_mut().find(|(j, _)| *j == id) {
            entry.1 = Arc::clone(response);
        } else {
            group.responses.push((id, Arc::clone(response)));
        }
        Ok(())
    }

    fn perform(multi: &Multi, responses: &[(i64, Arc<Self>)]) {
        for (id, response) in responses {
            let id = *id;
            let next = {
                let mut fields = response.fields();
                match &mut fields.body {
                    Body::Canceled | Body::Given(_) => {
                        // Canceled response
                        fields.body = Body::Queue(VecDeque::new());
                        continue;
                    }
                    Body::Queue(queue) => queue.pop_front(),
                }
            };

            match next {
                None => {
                    // Error chunk
                    let error = response.lock().error().map(Exception::transport);
                    multi.push(id, Activity::End(error));
                }
                Some(Queued::Request(options, mock)) => {
                    // First chunk
                    let mut offset = 0;
                    let result = mock
                        .get_status_code()
                        .and_then(|_| mock.get_headers(false))
                        .and_then(|_| Self::read_response(response, &options, &mock, &mut offset));
                    match result {
                        Ok(()) => multi.push(id, Activity::Chunk(Arc::new(DataChunk::first(0)))),
                        Err(e) => multi.push(id, Activity::End(Some(e))),
                    }
                }
                Some(Queued::Throw(e)) => multi.push(id, Activity::End(Some(e))),
                // Data or timeout chunk
                Some(Queued::Data(data)) => multi.push(id, Activity::Data(data)),
                Some(Queued::Timeout(chunk)) => multi.push(id, Activity::Chunk(chunk)),
            }
        }
    }

    fn select(_multi: &Multi, _responses: &[(i64, Arc<Self>)], _timeout: f64) -> i32 {
        42
    }

    fn close(&self) {
        self.fields().body = Body::Queue(VecDeque::new());
    }
}

impl ResponseInterface for MockResponse {
    fn get_status_code(&self) -> Result<i64> {
        transport::get_status_code(&self.arc())
    }

    fn get_headers(&self, throw: bool) -> Result<PhpArray> {
        transport::get_headers(&self.arc(), throw)
    }

    fn get_content(&self, throw: bool) -> Result<PhpString> {
        transport::get_content(&self.arc(), throw)
    }

    fn to_array(&self, throw: bool) -> Result<PhpArray> {
        transport::to_array(&self.arc(), throw)
    }

    /// `cancel()`: also reports the progress with the new info.
    fn cancel(&self) {
        {
            let mut core = self.lock();
            core.info.insert("canceled", Value::Bool(true));
            core.info
                .insert("error", Value::from("Response has been canceled."));
        }
        self.fields().body = Body::Canceled;

        let on_progress = option(&self.get_request_options(), "on_progress");
        let (offset, dl_size) = {
            let core = self.lock();
            (core.offset, download_size(&core))
        };
        // PHP lets an exception from the callback escape cancel(); here it
        // has nowhere to go.
        let _ = progress(&on_progress, offset, dl_size, self);
    }

    fn get_info(&self, info_type: Option<&str>) -> Value {
        transport::get_info(&self.lock(), info_type)
    }

    fn destruct(self: Arc<Self>) -> Result<()> {
        Self::destruct(&self)
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }

    fn to_stream(self: Arc<Self>, throw: bool) -> Option<Result<ResponseResource>> {
        Some(transport::to_stream(&self, throw))
    }
}

impl fmt::Debug for MockResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Symfony\\Component\\HttpClient\\Response\\MockResponse")
    }
}

//! Port of Symfony\Component\HttpClient\Internal\HttplugWaitLoop.php:
//! the event loop of `HttplugClient`'s promises ([`HttplugWaitLoop`]), and
//! `createPsr7Response()`, which `Psr18Client` and `HttplugClient` use to
//! turn a response of this component into a PSR-7 response.
//!
//! The promise pool (`\SplObjectStorage` keyed by response) is a list of
//! `(response, request, promise)` entries; a response is found by
//! identity. A PSR-7 response that a promise resolves to is a
//! [`Psr7ResponseObject`], a PHP object.
//!
//! PHP gives the body to the stream factory as the resource
//! `$response->toStream(false)` (or `StreamWrapper::createResource()`)
//! opens, and the factory wraps it in a PSR-7 stream. php-value has no user
//! stream wrappers, so that resource is a [`ResponseResource`], not a
//! `Value::Resource` that a `StreamFactoryInterface` can take. So
//! [`BodyStream`] is the PSR-7 stream here: it follows the rules of
//! Nyholm's `Stream` on a resource (the factory upstream falls back to),
//! with the resource's own functions.
//!
//! Upstream: symfony/http-client Internal/HttplugWaitLoop.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{fmt, sync, time};

use guzzle_promises::promise_interface::PromiseInterface as _;
use guzzle_promises::{Promise as GuzzlePromise, utils as guzzle_utils};
use php_http_httplug::NetworkException;
use php_http_httplug::exception::Request as HttplugRequest;
use php_http_promise::Throws;
use php_value::stream::Resource;
use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use psr_http_factory::{ResponseFactoryInterface, StreamFactoryInterface};
use psr_http_message::{MessageInterface, StreamInterface, Whence};

use crate::contracts::{HttpClientInterface, Response};
use crate::exception::{Exception, Result};
use crate::internal::user_stream::UserWrapper as _;
use crate::response::stream_wrapper::{ResponseResource, StreamWrapper};

/// `\RuntimeException`.
const RUNTIME_EXCEPTION: &str = "RuntimeException";

/// `\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str = "InvalidArgumentException";

/// The [`Exception`] as the PHP object PSR-7 code throws.
pub(crate) fn thrown(e: &Exception) -> Thrown {
    let mut thrown = Thrown::new(e.class(), e.message().clone(), e.code());
    if let Some(previous) = e.previous() {
        thrown.previous = Some(Box::new(self::thrown(previous)));
    }
    thrown
}

fn runtime(message: impl Into<PhpString>) -> Thrown {
    Thrown::new(RUNTIME_EXCEPTION, message, 0)
}

/// `preg_match('#^HTTP/\d+(?:\.\d+)? (?:\d\d\d) (.+)#', $h, $m)`: `$m[1]`.
fn reason_phrase(h: &[u8]) -> Option<&[u8]> {
    fn digits(s: &[u8]) -> usize {
        s.iter().take_while(|b| b.is_ascii_digit()).count()
    }

    let rest = h.strip_prefix(b"HTTP/")?;
    let major = digits(rest);
    if major == 0 {
        return None;
    }
    let mut rest = rest.get(major..)?;
    if let Some(minor) = rest.strip_prefix(b".") {
        let n = digits(minor);
        if n > 0 {
            rest = minor.get(n..)?;
        }
    }
    let rest = rest.strip_prefix(b" ")?;
    if digits(rest.get(..3)?) != 3 {
        return None;
    }
    let rest = rest.get(3..)?.strip_prefix(b" ")?;
    // `.` does not match a newline.
    let end = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
    let phrase = rest.get(..end)?;
    (!phrase.is_empty()).then_some(phrase)
}

/// `HttplugWaitLoop::createPsr7Response($responseFactory, $streamFactory,
/// $client, $response, $buffer)`.
///
/// Without `buffer`, the body is a [`BodyStream`] on the response (see the
/// module documentation); with it, the stream factory's stream of the
/// whole content.
///
/// # Errors
///
/// What the response throws (its status code, headers or content), or a
/// PSR-7 exception other than the `\InvalidArgumentException` of an
/// invalid header, which is ignored.
pub fn create_psr7_response<R, S>(
    response_factory: &R,
    stream_factory: &S,
    client: sync::Arc<dyn HttpClientInterface>,
    response: Response,
    buffer: bool,
) -> Result<R::Response>
where
    R: ResponseFactoryInterface + ?Sized,
    S: StreamFactoryInterface + ?Sized,
{
    let status = response.get_status_code()?;
    let mut reason = None;
    if let Value::Array(lines) = response.get_info(Some("response_headers")) {
        for h in lines.values() {
            let Some(h) = h.to_php_string() else {
                continue;
            };
            let h = h.as_bytes();
            if h.len() >= 11
                && h.get(4) == Some(&b'/')
                && let Some(phrase) = reason_phrase(h)
            {
                reason = Some(phrase.to_vec());
            }
        }
    }

    let headers = response.get_headers(false)?;
    if 1000 < headers.len() {
        return Err(Exception::transport(
            "The response has more than 1000 headers.",
        ));
    }

    let empty_response = response_factory.create_response(status, reason.as_deref());
    let mut with_headers = None;

    // Header values are validated one by one on the response that has no header yet,
    // then each header name is added with a single call.
    for (name, values) in &headers {
        let name = match name {
            Key::Int(i) => PhpString::from(i.to_string()),
            Key::Str(s) => s.clone(),
        };
        let Value::Array(values) = values else {
            continue;
        };
        let mut valid = Vec::new();
        for value in values.values() {
            let value = value.to_php_string().unwrap_or_default();
            match empty_response.with_added_header(name.as_bytes(), value.clone().into()) {
                Ok(_) => valid.push(value),
                // An invalid header is ignored.
                Err(e) if e.class == INVALID_ARGUMENT_EXCEPTION => {}
                Err(e) => return Err(Exception::from(e)),
            }
        }
        if !valid.is_empty() {
            let psr_response = with_headers.as_ref().unwrap_or(&empty_response);
            with_headers = Some(
                psr_response
                    .with_added_header(name.as_bytes(), valid.into())
                    .map_err(Exception::from)?,
            );
        }
    }
    let psr_response = with_headers.unwrap_or(empty_response);

    let body = if buffer {
        stream_factory.create_stream(response.get_content(false)?.as_bytes())
    } else {
        let resource = StreamWrapper::create_resource(response, Some(client))?;
        BodyStream::create(resource)
    };

    if body.is_seekable() {
        // A \RuntimeException is ignored.
        let _ = body.seek(0, Whence::Set);
    }

    psr_response.with_body(body).map_err(Exception::from)
}

/// `TransportExceptionInterface`.
const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// A PSR-7 response as a PHP object: the value of a fulfilled
/// `HttplugClient` promise. Its class is the PSR-7 interface, as the
/// response type carries no PHP class name.
pub struct Psr7ResponseObject<T>(pub T);

impl<T> Psr7ResponseObject<T> {
    /// `Psr\Http\Message\ResponseInterface`.
    pub const CLASS: &'static str = "Psr\\Http\\Message\\ResponseInterface";
}

impl<T: Send + Sync + 'static> Psr7ResponseObject<T> {
    /// The response a PHP value holds, if it is one of type `T`.
    pub fn of(value: &Value) -> Option<&T> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| &object.0)
    }
}

impl<T> fmt::Debug for Psr7ResponseObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::CLASS)
    }
}

impl<T: Send + Sync + 'static> PhpObject for Psr7ResponseObject<T> {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == Self::CLASS
    }
}

/// An entry of the promise pool: `$promisePool[$response] = [$request,
/// $promise]`.
struct Pooled {
    response: Response,
    request: HttplugRequest,
    promise: Arc<GuzzlePromise>,
}

/// `HttplugWaitLoop`.
pub struct HttplugWaitLoop<R, S> {
    client: Arc<dyn HttpClientInterface>,
    promise_pool: Mutex<Vec<Pooled>>,
    response_factory: R,
    stream_factory: S,
}

fn same(a: &Response, b: &Response) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

impl<R, S> HttplugWaitLoop<R, S> {
    /// The response factory.
    pub const fn response_factory(&self) -> &R {
        &self.response_factory
    }

    /// The stream factory.
    pub const fn stream_factory(&self) -> &S {
        &self.stream_factory
    }

    /// The client the loop streams with.
    pub fn client(&self) -> Arc<dyn HttpClientInterface> {
        Arc::clone(&self.client)
    }
}

impl<R, S> HttplugWaitLoop<R, S>
where
    R: ResponseFactoryInterface,
    R::Response: Send + Sync + 'static,
    S: StreamFactoryInterface,
{
    /// `new HttplugWaitLoop($client, $promisePool, $responseFactory,
    /// $streamFactory)`, with an empty pool.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        response_factory: R,
        stream_factory: S,
    ) -> Self {
        Self {
            client,
            promise_pool: Mutex::new(Vec::new()),
            response_factory,
            stream_factory,
        }
    }

    fn pool(&self) -> MutexGuard<'_, Vec<Pooled>> {
        self.promise_pool
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `$promisePool[$response] = [$request, $promise]`.
    pub fn add(&self, response: Response, request: HttplugRequest, promise: Arc<GuzzlePromise>) {
        let mut pool = self.pool();
        pool.retain(|entry| !same(&entry.response, &response));
        pool.push(Pooled {
            response,
            request,
            promise,
        });
    }

    /// `unset($promisePool[$response])`: the entry, if it was there.
    fn take(&self, response: &Response) -> Option<(HttplugRequest, Arc<GuzzlePromise>)> {
        let mut pool = self.pool();
        let i = pool
            .iter()
            .position(|entry| same(&entry.response, response))?;
        let entry = pool.remove(i);
        drop(pool);
        Some((entry.request, entry.promise))
    }

    /// `unset($promisePool[$response])`.
    pub fn remove(&self, response: &Response) {
        let _ = self.take(response);
    }

    /// `$promisePool->count()`.
    pub fn count(&self) -> i64 {
        i64::try_from(self.pool().len()).unwrap_or(i64::MAX)
    }

    /// `wait($pendingResponse, $maxDuration, $idleTimeout)`: streams the
    /// pool's responses and settles their promises; the count of promises
    /// still pending.
    ///
    /// # Errors
    ///
    /// What the stream or a queued Guzzle task throws.
    pub fn wait(
        &self,
        pending_response: Option<&Response>,
        max_duration: Option<f64>,
        idle_timeout: Option<f64>,
    ) -> Throws<i64> {
        let guzzle_queue = guzzle_utils::queue();
        let mut idle_timeout = idle_timeout;
        let mut remaining_duration = max_duration;
        let start_time = time::Instant::now();

        if max_duration == Some(0.0) {
            idle_timeout = Some(0.0);
        } else if let Some(max_duration) = max_duration {
            idle_timeout = Some(
                (max_duration / 5.0)
                    .min(idle_timeout.unwrap_or(max_duration))
                    .max(0.0),
            );
        }

        loop {
            let responses: Vec<Response> = self
                .pool()
                .iter()
                .map(|entry| Arc::clone(&entry.response))
                .collect();
            for item in self.client.stream(responses, idle_timeout) {
                let (response, chunk) = item.map_err(Exception::into_value)?;
                // `goto check_duration` skips the queue and the pending
                // response check.
                if self.on_chunk(&response, &chunk, max_duration.is_some()) {
                    guzzle_queue.run()?;

                    if pending_response.is_some_and(|pending| same(pending, &response)) {
                        return Ok(self.count());
                    }
                }

                // check_duration:
                if let (Some(max_duration), Some(idle)) = (max_duration, idle_timeout)
                    && idle != 0.0
                {
                    let remaining = (max_duration - start_time.elapsed().as_secs_f64()).max(0.0);
                    remaining_duration = Some(remaining);
                    if idle > remaining {
                        idle_timeout = Some(remaining / 5.0);
                        break;
                    }
                }
            }

            let count = self.count();
            if count == 0 {
                return Ok(0);
            }
            if remaining_duration.is_some_and(|remaining| remaining <= 0.0) {
                return Ok(count);
            }
        }
    }

    /// The `try` block of one chunk: `false` for `goto check_duration`.
    fn on_chunk(
        &self,
        response: &Response,
        chunk: &crate::contracts::Chunk,
        timeouts: bool,
    ) -> bool {
        let outcome = (|| -> Result<bool> {
            if timeouts && chunk.is_timeout()? {
                return Ok(false);
            }
            if chunk.is_first()? {
                // Deactivate throwing on 3/4/5xx
                response.get_status_code()?;
            }
            if !chunk.is_last()? {
                return Ok(false);
            }
            let is_pooled = self
                .pool()
                .iter()
                .any(|entry| same(&entry.response, response));
            if is_pooled {
                let psr_response = create_psr7_response(
                    &self.response_factory,
                    &self.stream_factory,
                    Arc::clone(&self.client),
                    Arc::clone(response),
                    true,
                )?;
                // What resolve() throws finds no entry in the catch below.
                if let Some((_, promise)) = self.take(response) {
                    let _ = promise.resolve(Value::new_object(Psr7ResponseObject(psr_response)));
                }
            }
            Ok(true)
        })();
        match outcome {
            Ok(go_on) => go_on,
            Err(e) => {
                if let Some((request, promise)) = self.take(response) {
                    Self::reject(&promise, request, e);
                }
                true
            }
        }
    }

    /// `$promise->reject($e)`, a `TransportExceptionInterface` wrapped in
    /// a `NetworkException`.
    fn reject(promise: &GuzzlePromise, request: HttplugRequest, e: Exception) {
        let reason = if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) {
            NetworkException::new(e.message().clone(), request, Some(e.into_value())).into_value()
        } else {
            e.into_value()
        };
        let _ = promise.reject(reason);
    }
}

/// The state of a [`BodyStream`]; `stream` is `None` once detached.
struct State {
    stream: Option<ResponseResource>,
    size: Option<i64>,
    seekable: bool,
}

/// Nyholm's `Stream::create($resource)` on the resource of a response's
/// `toStream()`: a read-only PSR-7 stream.
///
/// `detach()` gives no `Value::Resource` (there is none) and drops the
/// stream. `getMetadata()` knows only the keys `mode` (`r`, as `toStream()`
/// opens) and `seekable`.
pub struct BodyStream {
    state: Mutex<State>,
}

impl fmt::Debug for BodyStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Nyholm\\Psr7\\Stream")
    }
}

impl BodyStream {
    /// `Stream::create($resource)`: seekable when `fseek($stream, 0,
    /// SEEK_CUR)` succeeds (PHP reports a user stream with
    /// `stream_seek()` as seekable).
    pub fn create(mut stream: ResponseResource) -> psr_http_message::Stream {
        let seekable = matches!(stream.fseek(0, 1), Ok(0));
        sync::Arc::new(Self {
            state: Mutex::new(State {
                stream: Some(stream),
                size: None,
                seekable,
            }),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `__toString()`, with what it throws.
    ///
    /// # Errors
    ///
    /// What `seek()` or `getContents()` throws.
    pub fn try_to_string(&self) -> std::result::Result<PhpString, Thrown> {
        if self.is_seekable() {
            self.seek(0, Whence::Set)?;
        }
        self.get_contents()
    }
}

fn detached() -> Thrown {
    runtime("Stream is detached")
}

impl StreamInterface for BodyStream {
    fn to_php_string(&self) -> PhpString {
        self.try_to_string().unwrap_or_default()
    }

    fn close(&self) -> std::result::Result<(), Thrown> {
        self.detach();
        Ok(())
    }

    fn detach(&self) -> Option<Resource> {
        let mut state = self.lock();
        if state.stream.take().is_some() {
            state.size = None;
            state.seekable = false;
        }
        None
    }

    /// `fstat($stream)['size']`: the wrapper's `stream_stat()`, with what
    /// it throws.
    fn get_size(&self) -> std::result::Result<Option<i64>, Thrown> {
        let mut state = self.lock();
        if state.size.is_some() {
            return Ok(state.size);
        }
        let Some(stream) = state.stream.as_mut() else {
            return Ok(None);
        };
        let Some(stat) = stream.wrapper_mut().stream_stat().map_err(|e| thrown(&e))? else {
            return Ok(None);
        };
        let size = stat
            .get(&Key::from("size"))
            .map(php_value::numeric::int_cast);
        state.size = size;
        Ok(size)
    }

    fn tell(&self) -> std::result::Result<i64, Thrown> {
        self.lock()
            .stream
            .as_ref()
            .map(ResponseResource::ftell)
            .ok_or_else(detached)
    }

    fn eof(&self) -> bool {
        self.lock()
            .stream
            .as_mut()
            .is_none_or(ResponseResource::feof)
    }

    fn is_seekable(&self) -> bool {
        self.lock().seekable
    }

    fn seek(&self, offset: i64, whence: Whence) -> std::result::Result<(), Thrown> {
        let mut state = self.lock();
        let seekable = state.seekable;
        let stream = state.stream.as_mut().ok_or_else(detached)?;
        if !seekable {
            return Err(runtime("Stream is not seekable"));
        }
        if stream
            .fseek(offset, whence.as_int())
            .map_err(|e| thrown(&e))?
            == -1
        {
            return Err(runtime(format!(
                "Unable to seek to stream position \"{offset}\" with whence {}",
                whence.as_int()
            )));
        }
        Ok(())
    }

    fn is_writable(&self) -> bool {
        false
    }

    fn write(&self, _string: &[u8]) -> std::result::Result<i64, Thrown> {
        if self.lock().stream.is_none() {
            return Err(detached());
        }
        Err(runtime("Cannot write to a non-writable stream"))
    }

    fn is_readable(&self) -> bool {
        self.lock().stream.is_some()
    }

    fn read(&self, length: i64) -> std::result::Result<PhpString, Thrown> {
        let mut state = self.lock();
        let stream = state.stream.as_mut().ok_or_else(detached)?;
        let length = usize::try_from(length).unwrap_or(0);
        stream
            .fread(length)
            .map_err(|e| thrown(&e))?
            .ok_or_else(|| runtime("Unable to read from stream: "))
    }

    /// `getContents()`: a warning of the wrapper becomes a
    /// `\RuntimeException`, as Nyholm's error handler makes it.
    fn get_contents(&self) -> std::result::Result<PhpString, Thrown> {
        let mut state = self.lock();
        let stream = state.stream.as_mut().ok_or_else(detached)?;
        let _ = stream.wrapper_mut().take_warnings();
        let contents = stream.stream_get_contents().map_err(|e| {
            runtime(
                [
                    b"Unable to read stream contents: ".as_slice(),
                    e.message().as_bytes(),
                ]
                .concat(),
            )
        })?;
        if let Some(warning) = stream.wrapper_mut().take_warnings().into_iter().next() {
            return Err(runtime(format!(
                "Unable to read stream contents: {warning}"
            )));
        }
        Ok(contents)
    }

    fn get_metadata(&self, key: Option<&[u8]>) -> Value {
        let state = self.lock();
        if state.stream.is_none() {
            return match key {
                Some(key) if !key.is_empty() && key != b"0" => Value::Null,
                _ => Value::Array(PhpArray::new()),
            };
        }
        let mut meta = PhpArray::new();
        meta.insert("mode", Value::from("r"));
        meta.insert("seekable", Value::Bool(true));
        drop(state);
        match key {
            None => Value::Array(meta),
            Some(key) => meta
                .get(&Key::from(PhpString::from(key)))
                .cloned()
                .unwrap_or(Value::Null),
        }
    }
}

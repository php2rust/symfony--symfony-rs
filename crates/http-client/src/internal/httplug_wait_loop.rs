//! Port of Symfony\Component\HttpClient\Internal\HttplugWaitLoop.php:
//! `createPsr7Response()`, which `Psr18Client` and `HttplugClient` use to
//! turn a response of this component into a PSR-7 response.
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

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{fmt, sync};

use php_value::stream::Resource;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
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

    let mut psr_response = response_factory.create_response(status, reason.as_deref());

    for (name, values) in response.get_headers(false)?.iter() {
        let name = match name {
            Key::Int(i) => PhpString::from(i.to_string()),
            Key::Str(s) => s.clone(),
        };
        let Value::Array(values) = values else {
            continue;
        };
        for value in values.values() {
            let value = value.to_php_string().unwrap_or_default();
            match psr_response.with_added_header(name.as_bytes(), value.into()) {
                Ok(with) => psr_response = with,
                // An invalid header is ignored.
                Err(e) if e.class == INVALID_ARGUMENT_EXCEPTION => {}
                Err(e) => return Err(Exception::from(e)),
            }
        }
    }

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

    fn close(&self) {
        self.detach();
    }

    fn detach(&self) -> Option<Resource> {
        let mut state = self.lock();
        if state.stream.take().is_some() {
            state.size = None;
            state.seekable = false;
        }
        None
    }

    /// `fstat($stream)['size']`: the wrapper's `stream_stat()`.
    fn get_size(&self) -> Option<i64> {
        let mut state = self.lock();
        if state.size.is_some() {
            return state.size;
        }
        let stat = state.stream.as_mut()?.wrapper_mut().stream_stat().ok()?;
        let size = stat
            .get(&Key::from("size"))
            .map(php_value::numeric::int_cast)?;
        state.size = Some(size);
        Some(size)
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

//! Port of Symfony\Component\HttpClient\Response\AsyncContext.php: what a
//! chunk passthru of an `AsyncResponse` works with.
//!
//! PHP's context holds references to the response's `$passthru`,
//! `$response` and `$info`; here it shares the response's state. The
//! content buffer and the offset are copies taken when the passthru is
//! called, as in PHP.
//!
//! Upstream: symfony/http-client Response/AsyncContext.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock};

use crate::callback::{self, Callback};
use crate::chunk::DataChunk;
use crate::contracts::{Chunk, HttpClientInterface, Response};
use crate::exception::{Exception, Result};
use crate::internal::generator::Generator;
use crate::response::async_response::{ChunkIter, Passthru, State};
use crate::response::transport::{now, push_header};

/// The error for a `max_duration` that is over.
fn max_duration_reached(url: &Value) -> Exception {
    let url = url.to_php_string().unwrap_or_default();
    let message = [
        b"Max duration was reached for \"".as_slice(),
        url.as_bytes(),
        b"\".",
    ];
    Exception::transport(message.concat())
}

/// `AsyncContext`.
#[derive(Clone)]
pub struct AsyncContext {
    state: Arc<Mutex<State>>,
    client: Arc<dyn HttpClientInterface>,
    content: Option<Resource>,
    offset: i64,
}

impl fmt::Debug for AsyncContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Symfony\\Component\\HttpClient\\Response\\AsyncContext")
    }
}

/// `$info[$name] ?? null`.
fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or_default()
}

/// `$a + $b` for arrays.
pub(crate) fn union(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = a.clone();
    for (k, v) in b.iter() {
        if out.get(k).is_none() {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// The `on_progress` option that gives the listener `$info + $thisInfo`
/// where `$thisInfo` is the async response's own info, read when called.
pub(crate) fn wrap_on_progress(on_progress: Value, state: Weak<Mutex<State>>) -> Value {
    Callback::object(move |arguments| {
        let info = match arguments.get(2) {
            Some(Value::Array(info)) => info.clone(),
            _ => PhpArray::new(),
        };
        let this_info = state.upgrade().map_or_else(PhpArray::new, |state| {
            state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .info
                .clone()
        });
        let mut forwarded: Vec<Value> = arguments.iter().take(2).cloned().collect();
        forwarded.push(Value::Array(union(&this_info, &info)));
        callback::call(&on_progress, &forwarded)
    })
}

impl AsyncContext {
    pub(crate) fn new(
        state: Arc<Mutex<State>>,
        client: Arc<dyn HttpClientInterface>,
        content: Option<Resource>,
        offset: i64,
    ) -> Self {
        Self {
            state,
            client,
            content,
            offset,
        }
    }

    /// `new AsyncContext($passthru, $client, $response, $info, $content,
    /// $offset)`: a context outside an `AsyncResponse`, as upstream's tests
    /// make one.
    pub fn standalone(
        passthru: Option<Passthru>,
        client: Arc<dyn HttpClientInterface>,
        response: Response,
        info: PhpArray,
        content: Option<Resource>,
        offset: i64,
    ) -> Self {
        let state = State::detached(Arc::clone(&client), response, info, passthru);
        Self::new(Arc::new(Mutex::new(state)), client, content, offset)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn response(&self) -> Response {
        Arc::clone(&self.lock().response)
    }

    /// `getStatusCode()`: the HTTP status without consuming the response.
    pub fn get_status_code(&self) -> i64 {
        php2rs_compatibility_tools::value::numeric::int_cast(
            &self.response().get_info(Some("http_code")),
        )
    }

    /// `getHeaders()`: the headers without consuming the response.
    pub fn get_headers(&self) -> PhpArray {
        let mut headers = PhpArray::new();

        let lines = match self.response().get_info(Some("response_headers")) {
            Value::Array(lines) => lines,
            _ => PhpArray::new(),
        };
        for h in lines.values() {
            let h = h.to_php_string().unwrap_or_default();
            let h = h.as_bytes();
            if 11 <= h.len() && b'/' == h[4] && is_status_line(h) {
                headers = PhpArray::new();
            } else if let Some(i) = h.iter().position(|b| *b == b':') {
                let name = h[..i].to_ascii_lowercase();
                let value = h[i + 1..].trim_ascii_start();
                let key = Key::from(PhpString::from(name));
                push_header(&mut headers, key, Value::String(PhpString::from(value)));
            }
        }

        headers
    }

    /// `getContent()`: the stream where the content is buffered, if it is.
    pub fn get_content(&self) -> Option<Resource> {
        self.content.clone()
    }

    /// `createChunk($data)`: a new chunk of content.
    pub fn create_chunk(&self, data: impl Into<PhpString>) -> Chunk {
        Arc::new(DataChunk::new(self.offset, data))
    }

    /// `pause($duration)`: pauses the request for the given seconds.
    ///
    /// # Errors
    ///
    /// What the pause handler throws.
    pub fn pause(&self, duration: f64) -> Result<()> {
        let pause = self.response().get_info(Some("pause_handler"));
        if callback::is_callable(&pause) {
            callback::call(&pause, &[Value::Float(duration)])?;
        } else if 0.0 < duration {
            let max_duration_expiry = self.lock().max_duration_expiry;
            if 0.0 != max_duration_expiry && max_duration_expiry <= now() + duration {
                let left = (max_duration_expiry - now()).max(0.0);
                sleep(left);

                return Err(max_duration_reached(&self.get_info(Some("url"))));
            }

            sleep(duration);
        }
        Ok(())
    }

    /// `cancel()`: cancels the request and gives the last chunk to yield.
    pub fn cancel(&self) -> Chunk {
        let response = {
            let mut state = self.lock();
            state.info.insert("canceled", Value::Bool(true));
            state
                .info
                .insert("error", Value::from("Response has been canceled."));
            Arc::clone(&state.response)
        };
        response.cancel();

        Arc::new(DataChunk::last(0))
    }

    /// `getInfo($type)`: the current info of the response.
    pub fn get_info(&self, info_type: Option<&str>) -> Value {
        let (info, response) = {
            let state = self.lock();
            (state.info.clone(), Arc::clone(&state.response))
        };
        match info_type {
            Some(name) => match get(&info, name) {
                Value::Null => response.get_info(Some(name)),
                value => value,
            },
            None => match response.get_info(None) {
                Value::Array(inner) => Value::Array(union(&info, &inner)),
                _ => Value::Array(info),
            },
        }
    }

    /// `setInfo($type, $value)`: attaches an info to the response.
    ///
    /// # Errors
    ///
    /// PHP's `LogicException` for `canceled`.
    pub fn set_info(&self, info_type: &str, value: Value) -> Result<&Self> {
        let mut state = self.lock();
        if "canceled" == info_type && !value.identical(&get(&state.info, "canceled")) {
            return Err(Exception::other(
                "LogicException",
                "You cannot set the \"canceled\" info directly.",
            ));
        }

        if value.is_null() {
            state.info.remove(&Key::from(info_type));
        } else {
            state.info.insert(info_type, value);
        }

        drop(state);
        Ok(self)
    }

    /// `getResponse()`: the response being processed.
    pub fn get_response(&self) -> Response {
        self.response()
    }

    /// `replaceRequest($method, $url, $options)`: replaces the response
    /// being processed by a new request's.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the max duration is reached, or what
    /// the client's `request()` throws.
    pub fn replace_request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        let mut options = options;
        let info = self.response().get_info(None);
        let info = match info {
            Value::Array(info) => info,
            _ => PhpArray::new(),
        };
        self.push_previous_info(info.clone());
        let on_progress = get(&options, "on_progress");
        if !on_progress.is_null() {
            options.insert(
                "on_progress",
                wrap_on_progress(on_progress, Arc::downgrade(&self.state)),
            );
        }
        let max_duration =
            php2rs_compatibility_tools::value::numeric::float_cast(&get(&info, "max_duration"));
        let max_duration_expiry = {
            let mut state = self.lock();
            if 0.0 == state.max_duration_expiry && 0.0 < max_duration {
                let total_time = php2rs_compatibility_tools::value::numeric::float_cast(&get(
                    &info,
                    "total_time",
                ));
                state.max_duration_expiry = now() + max_duration - total_time;
            }
            state.max_duration_expiry
        };
        if 0.0 != max_duration_expiry {
            let left = max_duration_expiry - now();
            options.insert("max_duration", Value::Float(left));
            if 0.0 >= left {
                return Err(max_duration_reached(&get(&info, "url")));
            }
        }

        let mut request_options = PhpArray::new();
        request_options.insert("buffer", Value::Bool(false));
        let response = self
            .client
            .request(method, url, union(&request_options, &options))?;
        self.lock().response = Arc::clone(&response);
        Ok(response)
    }

    fn push_previous_info(&self, info: PhpArray) {
        let mut state = self.lock();
        let mut previous = match get(&state.info, "previous_info") {
            Value::Array(previous) => previous,
            _ => PhpArray::new(),
        };
        let _ = previous.push(Value::Array(info));
        state.info.insert("previous_info", Value::Array(previous));
    }

    /// `replaceResponse($response)`: replaces the response being processed
    /// by another one.
    pub fn replace_response(&self, response: Response) -> Response {
        let info = match self.response().get_info(None) {
            Value::Array(info) => info,
            _ => PhpArray::new(),
        };
        self.push_previous_info(info);
        self.lock().response = Arc::clone(&response);
        response
    }

    /// `passthru($passthru)`: replaces or removes the chunk filter; with
    /// none, the next chunk is yielded as it is and the filter removed.
    pub fn passthru(&self, passthru: Option<Passthru>) {
        let passthru = passthru.unwrap_or_else(|| {
            Arc::new(|chunk: Chunk, context: Self| -> Result<Option<ChunkIter>> {
                Ok(Some(Box::new(Generator::new(move |co| async move {
                    context.lock().passthru = None;

                    co.yield_(chunk).await;
                    Ok(())
                }))))
            })
        });
        self.lock().passthru = Some(passthru);
    }
}

/// `preg_match('#^HTTP/\d+(?:\.\d+)? ([123456789]\d\d)(?: |$)#', $h)`.
fn is_status_line(h: &[u8]) -> bool {
    let Some(rest) = h.strip_prefix(b"HTTP/") else {
        return false;
    };
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return false;
    }
    let mut rest = &rest[digits..];
    if let Some(after) = rest.strip_prefix(b".") {
        let decimals = after.iter().take_while(|b| b.is_ascii_digit()).count();
        if decimals > 0 {
            rest = &after[decimals..];
        }
    }
    let Some(rest) = rest.strip_prefix(b" ") else {
        return false;
    };
    rest.len() >= 3
        && (b'1'..=b'9').contains(&rest[0])
        && rest[1].is_ascii_digit()
        && rest[2].is_ascii_digit()
        && (rest.len() == 3 || rest[3] == b' ')
}

/// `time_nanosleep()` for `seconds`; a mocked clock moves instead.
fn sleep(seconds: f64) {
    if clock::is_mocked() {
        #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) cast")]
        clock::usleep((1e6 * seconds) as i64);
    } else {
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
    }
}

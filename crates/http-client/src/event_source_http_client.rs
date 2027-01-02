//! Port of Symfony\Component\HttpClient\EventSourceHttpClient.php: a
//! decorator that reads `text/event-stream` bodies as
//! [`ServerSentEvent`] chunks and reconnects, with `Last-Event-ID`, when
//! the stream breaks.
//!
//! PHP's anonymous `$state` object is [`State`], one per request, shared
//! by the passthru calls. The passthru's copy of `$options` is cloned per
//! call, as PHP's by-value `use` gives each call its own.
//!
//! Upstream: symfony/http-client EventSourceHttpClient.php

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::async_decorator_trait;
use crate::chunk::{DataChunk, ServerSentEvent};
use crate::contracts::{Chunk, HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Kind, Result};
use crate::http_client_trait::{HttpClientTrait, normalize_headers};
use crate::internal::generator::{Co, Generator};
use crate::response::{AsyncContext, AsyncResponse, ChunkIter, Passthru};
use crate::retry::generic_retry_strategy::IDEMPOTENT_METHODS;

const CLASS: &str = "Symfony\\Component\\HttpClient\\EventSourceHttpClient";
const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `EventSourceHttpClient`.
pub struct EventSourceHttpClient<C> {
    client: Arc<C>,
    reconnection_time: f64,
    trait_: HttpClientTrait,
}

impl<C: HttpClientInterface + 'static> EventSourceHttpClient<C> {
    /// `new EventSourceHttpClient($client, $reconnectionTime)`; PHP's
    /// default reconnection time is 10 seconds.
    pub fn new(client: C, reconnection_time: f64) -> Self {
        Self {
            client: Arc::new(client),
            reconnection_time,
            trait_: HttpClientTrait::new(CLASS),
        }
    }

    /// `connect($url, $options, $method)`: the request with the event
    /// stream headers and without buffering.
    ///
    /// # Errors
    ///
    /// What `request()` throws, or an `InvalidArgumentException` for
    /// invalid headers.
    pub fn connect(&self, url: &[u8], options: PhpArray, method: &str) -> Result<Response> {
        let mut headers = PhpArray::new();
        headers.insert("Accept", Value::from("text/event-stream"));
        headers.insert("Cache-Control", Value::from("no-cache"));
        let mut defaults = PhpArray::new();
        defaults.insert("buffer", Value::Bool(false));
        defaults.insert("headers", Value::Array(headers));

        let options = self
            .trait_
            .merge_default_options(options, &defaults, true)?;
        self.request(method, url, options)
    }
}

/// The anonymous `$state` object.
struct State {
    buffer: Option<Vec<u8>>,
    last_event_id: Option<Vec<u8>>,
    reconnection_time: f64,
    last_error: Option<f64>,
    first_chunk_seen: bool,
}

/// What each passthru call shares.
struct EventSource {
    method: String,
    url: Vec<u8>,
    options: PhpArray,
    state: Mutex<State>,
}

impl EventSource {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `hrtime(true) / 1E9`: seconds on a monotonic clock.
fn hrtime() -> f64 {
    static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
    ORIGIN.elapsed().as_secs_f64()
}

fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// Compiles one of upstream's patterns.
fn pattern(pattern: &'static str) -> std::result::Result<Pcre, String> {
    Pcre::new(pattern.as_bytes()).map_err(|e| format!("{pattern}: {e:?}"))
}

static EVENT_STREAM: LazyLock<std::result::Result<Pcre, String>> =
    LazyLock::new(|| pattern("/^text\\/event-stream(;|$)/i"));
static EVENT_SEPARATOR: LazyLock<std::result::Result<Pcre, String>> =
    LazyLock::new(|| pattern("/((?:\\r?\\n[\\r\\n]|\\r\\r)[\\r\\n]*)/"));
static EMPTY_ID: LazyLock<std::result::Result<Pcre, String>> =
    LazyLock::new(|| pattern("/(?:^|[\\r\\n])id(?:: ?)?[\\r\\n]/"));
static HAS_FIELD: LazyLock<std::result::Result<Pcre, String>> =
    LazyLock::new(|| pattern("/(?:^|\\r\\n|[\\r\\n])[^:\\r\\n]/"));

fn compiled(regex: &'static LazyLock<std::result::Result<Pcre, String>>) -> Result<&'static Pcre> {
    regex
        .as_ref()
        .map_err(|e| Exception::other("LogicException", e.clone()))
}

fn preg_error(e: &impl std::fmt::Debug) -> Exception {
    Exception::other("LogicException", format!("{e:?}"))
}

fn preg_match(
    regex: &'static LazyLock<std::result::Result<Pcre, String>>,
    subject: &[u8],
) -> Result<bool> {
    compiled(regex)?
        .is_match(subject)
        .map_err(|e| preg_error(&e))
}

/// `preg_split($pattern, $subject, -1, PREG_SPLIT_DELIM_CAPTURE)` for a
/// pattern with one group that never matches empty.
fn preg_split_delim_capture(regex: &Pcre, subject: &[u8]) -> Result<Vec<Vec<u8>>> {
    let mut pieces = Vec::new();
    let mut start = 0;
    while let Some(groups) = regex
        .captures_from(subject, start)
        .map_err(|e| preg_error(&e))?
    {
        let Some((match_start, match_end)) = groups.first().copied().flatten() else {
            break;
        };
        pieces.push(subject[start..match_start].to_vec());
        if let Some((group_start, group_end)) = groups.get(1).copied().flatten() {
            pieces.push(subject[group_start..group_end].to_vec());
        }
        start = match_end;
    }
    pieces.push(subject[start..].to_vec());
    Ok(pieces)
}

/// The `try` part: whether the chunk goes through as it is.
fn goes_through(chunk: &Chunk, context: &AsyncContext, is_timeout: &mut bool) -> Result<bool> {
    *is_timeout = chunk.is_timeout()?;

    Ok(chunk.get_informational_status()?.is_some()
        || context.get_info(Some("canceled")).is_truthy())
}

fn content_type(context: &AsyncContext) -> Vec<u8> {
    match get(&context.get_headers(), "content-type") {
        Value::Array(values) => values
            .values()
            .next()
            .and_then(Value::to_php_string)
            .map_or_else(Vec::new, |value| value.as_bytes().to_vec()),
        _ => Vec::new(),
    }
}

async fn on_chunk(
    co: Co<Chunk>,
    chunk: Chunk,
    context: AsyncContext,
    source: Arc<EventSource>,
) -> Result<()> {
    let mut is_timeout = false;
    let last_error = {
        let mut state = source.state();
        if state.buffer.is_some() {
            context.set_info("reconnection_time", Value::Float(state.reconnection_time))?;
        }
        state.last_error.take()
    };

    match goes_through(&chunk, &context, &mut is_timeout) {
        Ok(true) => {
            co.yield_(chunk).await;

            return Ok(());
        }
        Ok(false) => {}
        Err(e) if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) => {
            return on_transport_error(co, chunk, context, &source, last_error, is_timeout).await;
        }
        Err(e) => return Err(e),
    }

    if chunk.is_first()? {
        let content_type = content_type(&context);
        if preg_match(&EVENT_STREAM, &content_type)? {
            source.state().buffer = Some(Vec::new());
        } else if last_error.is_some()
            || (source.state().buffer.is_some() && 200 == context.get_status_code())
        {
            let url = context
                .get_info(Some("url"))
                .to_php_string()
                .unwrap_or_default();
            let message = [
                b"Response content-type is \"".as_slice(),
                &content_type,
                b"\" while \"text/event-stream\" was expected for \"",
                url.as_bytes(),
                b"\".",
            ]
            .concat();
            return Err(Exception::new(Kind::EventSource, message));
        } else {
            context.passthru(None);
        }

        let first_seen = std::mem::replace(&mut source.state().first_chunk_seen, true);
        if !first_seen {
            co.yield_(chunk).await;
        }

        return Ok(());
    }

    if chunk.is_last()? {
        let buffer = source.state().buffer.replace(Vec::new());
        if buffer.as_deref() != Some(b"".as_slice()) {
            let data: Chunk = Arc::new(DataChunk::new(-1, buffer.unwrap_or_default()));
            co.yield_(data).await;
        }

        co.yield_(chunk).await;

        return Ok(());
    }

    let data = chunk.get_content()?;
    let end_of_event = compiled(&EVENT_SEPARATOR)?;
    let events = {
        let mut state = source.state();
        let buffer = state.buffer.get_or_insert_default();
        // The buffer holds no end of event, so the next one starts in its last 2 bytes ("\r\n") at the earliest
        let offset = buffer.len().saturating_sub(2);
        buffer.extend_from_slice(data.as_bytes());

        if end_of_event
            .captures_from(buffer, offset)
            .map_err(|e| preg_error(&e))?
            .is_none()
        {
            return Ok(());
        }

        let mut events = preg_split_delim_capture(end_of_event, buffer)?;
        state.buffer = events.pop();
        events
    };

    for pair in events.chunks(2) {
        let text = pair.concat();
        if !preg_match(&HAS_FIELD, &text)? {
            let data: Chunk = Arc::new(DataChunk::new(-1, text));
            co.yield_(data).await;

            continue;
        }

        let has_empty_id = preg_match(&EMPTY_ID, &text)?;
        let event = ServerSentEvent::new(text);

        // An empty id resets the cursor, while an event without an id keeps it.
        if !event.get_id().is_empty() || has_empty_id {
            context.set_info("last_event_id", Value::String(event.get_id().into()))?;
            source.state().last_event_id = Some(event.get_id().to_vec());
        }

        if event.get_retry() != 0.0 {
            context.set_info("reconnection_time", Value::Float(event.get_retry()))?;
            source.state().reconnection_time = event.get_retry();
        }

        let event: Chunk = Arc::new(event);
        co.yield_(event).await;
    }

    Ok(())
}

/// The `catch (TransportExceptionInterface)` part: give the chunk, or
/// reconnect with `Last-Event-ID`.
async fn on_transport_error(
    co: Co<Chunk>,
    chunk: Chunk,
    context: AsyncContext,
    source: &EventSource,
    last_error: Option<f64>,
    is_timeout: bool,
) -> Result<()> {
    let (reconnect, last_event_id, reconnection_time) = {
        let mut state = source.state();
        let last_error = last_error.unwrap_or_else(hrtime);
        state.last_error = Some(last_error);
        let goes_through = state.buffer.is_none()
            || !IDEMPOTENT_METHODS.contains(&source.method.as_str())
            || (is_timeout && hrtime() - last_error < state.reconnection_time);
        if !goes_through {
            state.buffer = Some(Vec::new());
            state.last_error = Some(hrtime());
        }
        (
            !goes_through,
            state.last_event_id.clone(),
            state.reconnection_time,
        )
    };

    if !reconnect {
        co.yield_(chunk).await;

        return Ok(());
    }

    let mut options = source.options.clone();
    let mut headers = match get(&options, "headers") {
        Value::Array(headers) => headers,
        _ => PhpArray::new(),
    };
    if let Some(id) = last_event_id {
        let id = if id.is_empty() {
            Value::Null
        } else {
            Value::String(id.into())
        };
        headers.insert("Last-Event-ID", id);
        options.insert("headers", Value::Array(headers));
    }
    context.get_response().cancel();
    context.replace_request(&source.method, &source.url, options)?;
    if is_timeout {
        co.yield_(chunk).await;
    } else {
        context.pause(reconnection_time)?;
    }

    Ok(())
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for EventSourceHttpClient<C> {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn request(&self, method: &str, url: &[u8], mut options: PhpArray) -> Result<Response> {
        let mut buffer = None;

        let headers = normalize_headers(&get(&options, "headers"))?;
        if let Some(accept) = headers.get(&Key::from("accept")).filter(|v| v.is_truthy()) {
            let event_stream = ["Accept: text/event-stream", "accept: text/event-stream"]
                .iter()
                .any(|header| {
                    accept.identical(&Value::Array(PhpArray::list([Value::from(*header)])))
                });
            if event_stream {
                buffer = Some(Vec::new());
                let mut extra = match get(&options, "extra") {
                    Value::Array(extra) => extra,
                    _ => PhpArray::new(),
                };
                extra.insert("trace_content", Value::Bool(false));
                options.insert("extra", Value::Array(extra));
            }
        }

        let source = Arc::new(EventSource {
            method: method.to_owned(),
            url: url.to_vec(),
            options: options.clone(),
            state: Mutex::new(State {
                buffer,
                last_event_id: None,
                reconnection_time: self.reconnection_time,
                last_error: None,
                first_chunk_seen: false,
            }),
        });
        let passthru: Passthru = Arc::new(move |chunk: Chunk, context: AsyncContext| {
            let source = Arc::clone(&source);
            let body: ChunkIter = Box::new(Generator::new(move |co| {
                on_chunk(co, chunk, context, source)
            }));
            Ok(Some(body))
        });

        let client = Arc::clone(&self.client) as Arc<dyn HttpClientInterface>;
        Ok(AsyncResponse::new(
            client,
            method,
            url,
            options,
            Some(passthru),
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, CLASS)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options)?),
            reconnection_time: self.reconnection_time,
            trait_: HttpClientTrait::new(CLASS),
        })
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }
}

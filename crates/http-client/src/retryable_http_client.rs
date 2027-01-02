//! Port of Symfony\Component\HttpClient\RetryableHttpClient.php: retries
//! failing requests with a retry strategy.
//!
//! PHP's passthru keeps the retry count, the buffered body and the first
//! chunk in `static` variables of the closure, and the base URIs by
//! reference: here they are one state per request, shared by the
//! passthru.
//!
//! Upstream: symfony/http-client RetryableHttpClient.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::numeric::{float_cast, int_cast, is_numeric};
use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_log::LoggerInterface;

use crate::async_decorator_trait;
use crate::callback::{self, Callback};
use crate::contracts::{Chunk, HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Kind, Result};
use crate::http_client_trait::BodyCallback;
use crate::internal::array_body_caster;
use crate::internal::generator::{Co, Generator};
use crate::internal::http_date_trait::parse_http_date;
use crate::response::{AsyncContext, AsyncResponse, ChunkIter, Passthru};
use crate::retry::{GenericRetryStrategy, RetryStrategyInterface};

const CLASS: &str = "Symfony\\Component\\HttpClient\\RetryableHttpClient";
const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `RetryableHttpClient`.
pub struct RetryableHttpClient<C> {
    client: Arc<C>,
    strategy: Arc<dyn RetryStrategyInterface>,
    base_uris: PhpArray,
    /// `$defaultBody`: the `body` option of `with_options()`.
    default_body: Option<Value>,
    max_retries: i64,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl<C: HttpClientInterface + 'static> RetryableHttpClient<C> {
    /// `new RetryableHttpClient($client, $strategy, $maxRetries,
    /// $logger)`; no strategy is a `GenericRetryStrategy` with its
    /// defaults.
    pub fn new(
        client: C,
        strategy: Option<Arc<dyn RetryStrategyInterface>>,
        max_retries: i64,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            client: Arc::new(client),
            strategy: strategy.unwrap_or_else(|| Arc::new(GenericRetryStrategy::default())),
            base_uris: PhpArray::new(),
            default_body: None,
            max_retries,
            logger,
        }
    }
}

/// What PHP's passthru keeps in `static` variables.
#[derive(Default)]
struct RetryState {
    retry_count: i64,
    content: Vec<u8>,
    first_chunk: Option<Chunk>,
}

/// What a request's passthru works with.
struct Retry {
    method: String,
    url: Vec<u8>,
    options: PhpArray,
    max_retries: i64,
    body: BodyRewinder,
    base_uris: Mutex<PhpArray>,
    strategy: Arc<dyn RetryStrategyInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    state: Mutex<RetryState>,
}

impl Retry {
    fn state(&self) -> std::sync::MutexGuard<'_, RetryState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn null_answer(&self, called_with: &str) -> Exception {
        Exception::other(
            "LogicException",
            format!(
                "The \"{}::shouldRetry()\" method must not return null when called with {called_with}.",
                self.strategy.class()
            ),
        )
    }
}

/// `$options[$name] ?? null`.
fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// `shiftBaseUri($options, $baseUris)`: the options with the next base URI.
fn shift_base_uri(mut options: PhpArray, base_uris: &mut PhpArray) -> PhpArray {
    if base_uris.is_empty() {
        if matches!(get(&options, "base_uri"), Value::Array(_)) {
            options.remove(&Key::from("base_uri"));
        }

        return options;
    }

    let base_uri = if 1 < base_uris.len() {
        // array_shift(): the first value, integer keys renumbered
        let first = base_uris.values().next().cloned().unwrap_or(Value::Null);
        let mut shifted = PhpArray::new();
        for (key, value) in base_uris.iter().skip(1) {
            if matches!(key, Key::Int(_)) {
                let _ = shifted.push(value.clone());
            } else {
                shifted.insert(key.clone(), value.clone());
            }
        }
        *base_uris = shifted;
        first
    } else {
        base_uris.values().next().cloned().unwrap_or(Value::Null)
    };

    let base_uri = match base_uri {
        Value::Array(choices) => array_rand(&choices),
        other => other,
    };
    options.insert("base_uri", base_uri);

    options
}

/// `$array[array_rand($array)]`.
fn array_rand(array: &PhpArray) -> Value {
    let len = array.len();
    if 0 == len {
        return Value::Null;
    }
    let index = getrandom::u64().map_or(0, |drawn| {
        usize::try_from(drawn % u64::try_from(len).unwrap_or(1)).unwrap_or(0)
    });
    array.values().nth(index).cloned().unwrap_or(Value::Null)
}

/// `time()`.
fn time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// `getDelayFromHeader($headers)`: the delay `Retry-After` asks for, in
/// milliseconds.
#[expect(
    clippy::cast_possible_truncation,
    reason = "PHP's (int) cast of the delay, PHP_INT_MAX when it is greater"
)]
fn get_delay_from_header(headers: &PhpArray) -> Option<i64> {
    let Value::Array(values) = get(headers, "retry-after") else {
        return None;
    };
    let after = values.values().next().filter(|after| !after.is_null())?;
    let text = after.to_php_string().unwrap_or_default();
    if is_numeric(text.as_bytes()) {
        let delay = float_cast(after) * 1000.0;

        return (0.0 <= delay).then_some(delay as i64);
    }

    let time_to_retry = parse_http_date(text.as_bytes())?;

    Some(0.max(time_to_retry - time()).saturating_mul(1000))
}

/// `createBodyRewinder($options)`: rewinds the streams of the body, or
/// tells that the body was already read and cannot be sent again.
struct BodyRewinder {
    /// `$read`: whether a callable body was called.
    read: Arc<AtomicBool>,
    /// `$streams`: each stream with its position and whether it is
    /// seekable.
    streams: Vec<(Resource, Option<i64>, bool)>,
}

impl BodyRewinder {
    fn new(options: &mut PhpArray) -> Result<Self> {
        let read = Arc::new(AtomicBool::new(false));
        let mut streams = Vec::new();
        let mut collect = |stream: Resource| {
            let is_seekable = stream::stream_get_meta_data(&stream)
                .is_ok_and(|meta| get(&meta, "seekable").is_truthy());
            let offset = stream::ftell(&stream)?;
            streams.push((stream, offset, is_seekable));
            Ok(Value::Null)
        };

        match get(options, "body") {
            Value::Array(body) => {
                array_body_caster::cast(&body, &mut collect)?;
            }
            Value::Resource(body) => {
                collect(body)?;
            }
            Value::Object(body)
                if body
                    .downcast_ref::<BodyCallback>()
                    .is_some_and(BodyCallback::is_generator) => {}
            body if callback::is_callable(&body) => {
                let is_read = Arc::clone(&read);
                let body = if let Value::Object(object) = &body
                    && object.downcast_ref::<BodyCallback>().is_some()
                {
                    let object = Arc::clone(object);
                    BodyCallback::object(move |size| {
                        is_read.store(true, Ordering::Relaxed);
                        object
                            .downcast_ref::<BodyCallback>()
                            .map_or_else(|| Ok(Vec::new()), |body| body.read(size))
                    })
                } else {
                    Callback::object(move |arguments: &[Value]| {
                        is_read.store(true, Ordering::Relaxed);
                        callback::call(&body, arguments)
                    })
                };
                options.insert("body", body);
            }
            _ => {}
        }

        Ok(Self { read, streams })
    }

    /// Whether the body can be sent again, from where it started.
    fn rewind(&self) -> Result<bool> {
        if self.read.load(Ordering::Relaxed) {
            return Ok(false);
        }

        for (stream, offset, is_seekable) in &self.streams {
            if offset.is_none() || !is_seekable && stream::ftell(stream)? != *offset {
                return Ok(false);
            }
        }

        for (stream, offset, is_seekable) in &self.streams {
            if let Some(offset) = offset
                && *is_seekable
                && 0 != stream::fseek(stream, *offset, 0)?
            {
                return Ok(false);
            }
        }

        Ok(true)
    }
}

/// `passthru($context, $firstChunk, $content, $lastChunk)`: the chunks held
/// back, then the last one.
async fn passthru(co: &Co<Chunk>, context: &AsyncContext, retry: &Retry, last_chunk: Chunk) {
    context.passthru(None);

    let (first_chunk, body) = {
        let mut state = retry.state();
        (
            state.first_chunk.clone(),
            std::mem::take(&mut state.content),
        )
    };

    if let Some(first_chunk) = first_chunk {
        co.yield_(first_chunk).await;
    }

    if !body.is_empty() {
        let chunk = context.create_chunk(body);

        co.yield_(chunk).await;
    }

    co.yield_(last_chunk).await;
}

/// Whether the chunk goes through as it is:
/// `$context->getInfo('canceled') || $chunk->isTimeout() || null !==
/// $chunk->getInformationalStatus()`.
fn goes_through(chunk: &Chunk, context: &AsyncContext) -> Result<bool> {
    Ok(context.get_info(Some("canceled")).is_truthy()
        || chunk.is_timeout()?
        || chunk.get_informational_status()?.is_some())
}

/// The passthru's body for one chunk.
async fn on_chunk(
    co: Co<Chunk>,
    chunk: Chunk,
    context: AsyncContext,
    retry: Arc<Retry>,
) -> Result<()> {
    let mut exception = None;
    match goes_through(&chunk, &context) {
        Ok(true) => {
            co.yield_(chunk).await;

            return Ok(());
        }
        Ok(false) => {}
        // catch TransportExceptionInterface to send it to the strategy
        Err(e) if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) => exception = Some(e),
        Err(e) => return Err(e),
    }

    if let Some(exception) = &exception {
        // a blocked host stays blocked
        if std::iter::successors(Some(exception), |e| e.previous())
            .any(|e| matches!(e.kind(), Kind::BlockedHost))
        {
            passthru(&co, &context, &retry, chunk).await;

            return Ok(());
        }

        // always retry request that fail to resolve DNS
        if !context
            .get_info(Some("primary_ip"))
            .identical(&Value::from(""))
        {
            let should_retry = retry
                .strategy
                .should_retry(&context, None, Some(exception))?
                .ok_or_else(|| retry.null_answer("an exception"))?;

            if !should_retry {
                passthru(&co, &context, &retry, chunk).await;

                return Ok(());
            }
        }
    } else if chunk.is_first()? {
        match retry.strategy.should_retry(&context, None, None)? {
            Some(false) => {
                passthru(&co, &context, &retry, chunk).await;

                return Ok(());
            }
            // Body is needed to decide
            None => {
                let mut state = retry.state();
                state.first_chunk = Some(chunk);
                state.content.clear();

                return Ok(());
            }
            Some(true) => {}
        }
    } else {
        if !chunk.is_last()? {
            let data = chunk.get_content()?;
            retry.state().content.extend_from_slice(data.as_bytes());

            return Ok(());
        }

        let body = retry.state().content.clone();
        let should_retry = retry
            .strategy
            .should_retry(&context, Some(&body), None)?
            .ok_or_else(|| retry.null_answer("a body"))?;

        if !should_retry {
            passthru(&co, &context, &retry, chunk).await;

            return Ok(());
        }
    }

    if !retry.body.rewind()? {
        passthru(&co, &context, &retry, chunk).await;

        return Ok(());
    }

    retry_request(&chunk, &context, &retry, exception.as_ref())
}

/// The retry: the response canceled, the request sent again after the
/// delay.
#[expect(clippy::cast_precision_loss, reason = "PHP's $delay / 1000")]
fn retry_request(
    chunk: &Chunk,
    context: &AsyncContext,
    retry: &Retry,
    exception: Option<&Exception>,
) -> Result<()> {
    context.get_response().cancel();

    let delay = if let Some(delay) = get_delay_from_header(&context.get_headers()) {
        delay
    } else {
        let body = if exception.is_none() && chunk.is_last()? {
            Some(retry.state().content.clone())
        } else {
            None
        };
        retry
            .strategy
            .get_delay(context, body.as_deref(), exception)?
    };
    let retry_count = {
        let mut state = retry.state();
        state.retry_count += 1;
        state.content.clear();
        state.first_chunk = None;
        state.retry_count
    };

    if let Some(logger) = &retry.logger {
        let detail = match exception {
            Some(e) => format!(": {}", e.message()),
            None => format!(", status code: {}", context.get_status_code()),
        };
        logger.info(
            &format!("Try #{{count}} after {{delay}}ms{detail}"),
            psr_log::context([
                ("count", Value::Int(retry_count)),
                ("delay", Value::Int(delay)),
            ]),
        );
    }

    context.set_info("retry_count", Value::Int(retry_count))?;
    let options = {
        let mut base_uris = retry
            .base_uris
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        shift_base_uri(retry.options.clone(), &mut base_uris)
    };
    context.replace_request(&retry.method, &retry.url, options)?;
    context.pause(delay as f64 / 1000.0)?;

    if retry_count >= retry.max_retries {
        context.passthru(None);
    }

    Ok(())
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for RetryableHttpClient<C> {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        let base_uris = match options.get(&Key::from("base_uri")) {
            Some(base_uris) => base_uris.clone(),
            None => Value::Array(self.base_uris.clone()),
        };
        let mut base_uris = match base_uris {
            Value::Array(base_uris) => base_uris,
            _ => PhpArray::new(),
        };
        let mut options = shift_base_uri(options, &mut base_uris);

        let max_retries = match get(&options, "max_retries") {
            Value::Null => self.max_retries,
            value => int_cast(&value),
        };
        options.remove(&Key::from("max_retries"));

        let client = Arc::clone(&self.client) as Arc<dyn HttpClientInterface>;
        if max_retries <= 0 {
            return Ok(AsyncResponse::new(client, method, url, options, None)?);
        }

        if let Some(body) = &self.default_body
            && !options.contains_key(&Key::from("body"))
        {
            options.insert("body", body.clone());
        }
        let body = BodyRewinder::new(&mut options)?;
        let retry = Arc::new(Retry {
            method: method.to_owned(),
            url: url.to_vec(),
            options: options.clone(),
            max_retries,
            body,
            base_uris: Mutex::new(base_uris),
            strategy: Arc::clone(&self.strategy),
            logger: self.logger.clone(),
            state: Mutex::default(),
        });
        let passthru: Passthru = Arc::new(move |chunk: Chunk, context: AsyncContext| {
            let retry = Arc::clone(&retry);
            let body: ChunkIter = Box::new(Generator::new(move |co| {
                on_chunk(co, chunk, context, retry)
            }));
            Ok(Some(body))
        });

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

    fn with_options(&self, mut options: PhpArray) -> Result<Self> {
        let mut base_uris = self.base_uris.clone();
        if let Some(base_uri) = options.get(&Key::from("base_uri")).cloned() {
            if let Value::Array(uris) = base_uri {
                base_uris = uris;
                options.remove(&Key::from("base_uri"));
            } else {
                base_uris = PhpArray::new();
            }
        }

        let max_retries = match get(&options, "max_retries") {
            Value::Null => self.max_retries,
            value => int_cast(&value),
        };
        options.remove(&Key::from("max_retries"));
        let default_body = options
            .get(&Key::from("body"))
            .cloned()
            .or_else(|| self.default_body.clone());

        Ok(Self {
            client: Arc::new(self.client.with_options(options)?),
            strategy: Arc::clone(&self.strategy),
            base_uris,
            default_body,
            max_retries,
            logger: self.logger.clone(),
        })
    }

    fn default_options(&self) -> Option<&PhpArray> {
        self.client.default_options()
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }
}

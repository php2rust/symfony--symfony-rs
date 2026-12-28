//! Port of Symfony\Component\HttpClient\Response\AsyncResponse.php: a
//! response that wraps another one and lets a chunk passthru process its
//! content stream.
//!
//! PHP's passthru is a callable that returns a generator (or `null`); here
//! it is a [`Passthru`] that returns a [`ChunkIter`], usually a
//! [`Generator`] whose body is a port of the PHP generator's. The
//! response's `stream()` generator is a [`Generator`] too, so it runs as
//! far as its consumer asks, as PHP's does.
//!
//! PHP throws from `__destruct()`; Rust cannot, so [`AsyncResponse::
//! do_destruct`] gives the error, and `Drop` runs it and drops the error.
//!
//! Upstream: symfony/http-client Response/AsyncResponse.php

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::callback;
use crate::chunk::{DataChunk, ErrorChunk};
use crate::contracts::{
    Chunk, ChunkInterface, HttpClientInterface, Response, ResponseInterface, ResponseStream,
};
use crate::exception::{Exception, Result};
use crate::internal::generator::{Co, Generator};
use crate::response::async_context::{AsyncContext, union, wrap_on_progress};
use crate::response::stream_wrapper::{ResponseResource, StreamWrapper};
use crate::response::transport::{self, CommonResponse};

/// A chunk passthru's iterator of chunks; an `Err` is a throw.
pub type ChunkIter = Box<dyn Iterator<Item = Result<Chunk>> + Send>;

/// `callable(ChunkInterface, AsyncContext): ?\Iterator`.
pub type Passthru = Arc<dyn Fn(Chunk, AsyncContext) -> Result<Option<ChunkIter>> + Send + Sync>;

/// `AsyncResponse::class`.
const CLASS: &str = "Symfony\\Component\\HttpClient\\Response\\AsyncResponse";

/// `$yieldedState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Yielded {
    /// `FIRST_CHUNK_YIELDED`.
    First,
    /// `LAST_CHUNK_YIELDED`.
    Last,
}

/// The properties of an `AsyncResponse`, shared with its contexts.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $hasThrown property and the initializer flag"
)]
pub struct State {
    pub(crate) client: Option<Arc<dyn HttpClientInterface>>,
    pub(crate) response: Response,
    pub(crate) info: PhpArray,
    pub(crate) passthru: Option<Passthru>,
    stream: Option<ChunkIter>,
    yielded: Option<Yielded>,
    has_thrown: bool,
    /// `$shouldBuffer`: `null` once the first chunk was yielded.
    should_buffer: Value,
    content: Option<Resource>,
    offset: i64,
    initializer: bool,
    json_data: Option<PhpArray>,
    /// `$maxDurationExpiry`: `0.0` until a request was replaced.
    pub(crate) max_duration_expiry: f64,
}

impl State {
    /// The state a context made outside an `AsyncResponse` shares: the
    /// given response, info and passthru.
    pub(crate) fn detached(
        client: Arc<dyn HttpClientInterface>,
        response: Response,
        info: PhpArray,
        passthru: Option<Passthru>,
    ) -> Self {
        Self {
            client: Some(client),
            response,
            info,
            passthru,
            stream: None,
            yielded: None,
            has_thrown: false,
            should_buffer: Value::Bool(true),
            content: None,
            offset: 0,
            initializer: false,
            json_data: None,
            max_duration_expiry: 0.0,
        }
    }
}

/// `AsyncResponse`.
pub struct AsyncResponse {
    this: Weak<Self>,
    state: Arc<Mutex<State>>,
    /// Set on the twin that runs `__destruct()`, and once it ran.
    destructed: Arc<AtomicBool>,
}

impl fmt::Debug for AsyncResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CLASS)
    }
}

fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or_default()
}

fn logic(message: impl Into<PhpString>) -> Exception {
    Exception::other("LogicException", message)
}

/// `$a === $b` for responses.
fn same(a: &Response, b: &Response) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// The class of a response, as `get_debug_type()` gives it.
fn debug_type(response: &Response) -> String {
    format!("{response:?}")
}

/// `$asyncMap`: async responses by their wrapped response.
type AsyncMap = Mutex<Vec<(Response, Arc<AsyncResponse>)>>;

fn map_lock(map: &AsyncMap) -> MutexGuard<'_, Vec<(Response, Arc<AsyncResponse>)>> {
    map.lock().unwrap_or_else(PoisonError::into_inner)
}

fn map_get(map: &AsyncMap, response: &Response) -> Option<Arc<AsyncResponse>> {
    map_lock(map)
        .iter()
        .find(|(k, _)| same(k, response))
        .map(|(_, r)| Arc::clone(r))
}

fn map_contains(map: &AsyncMap, response: &Response) -> bool {
    map_lock(map).iter().any(|(k, _)| same(k, response))
}

fn map_insert(map: &AsyncMap, response: Response, r: Arc<AsyncResponse>) {
    let mut map = map_lock(map);
    if let Some(entry) = map.iter_mut().find(|(k, _)| same(k, &response)) {
        entry.1 = r;
    } else {
        map.push((response, r));
    }
}

fn map_remove(map: Option<&AsyncMap>, response: &Response) {
    if let Some(map) = map {
        map_lock(map).retain(|(k, _)| !same(k, response));
    }
}

/// The item a stream yields.
type Item = (Response, Chunk);

impl AsyncResponse {
    /// `new AsyncResponse($client, $method, $url, $options, $passthru)`.
    ///
    /// # Errors
    ///
    /// What the client's `request()` throws.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        method: &str,
        url: &[u8],
        options: PhpArray,
        passthru: Option<Passthru>,
    ) -> Result<Arc<Self>> {
        let mut options = options;
        let should_buffer = match get(&options, "buffer") {
            Value::Null => Value::Bool(true),
            other => other,
        };
        let mut info = PhpArray::new();
        info.insert("canceled", Value::Bool(false));

        let response_placeholder: Response = Arc::new(Placeholder);
        let state = Arc::new(Mutex::new(State {
            client: None,
            response: response_placeholder,
            info,
            passthru: None,
            stream: None,
            yielded: None,
            has_thrown: false,
            should_buffer,
            content: None,
            offset: 0,
            initializer: true,
            json_data: None,
            max_duration_expiry: 0.0,
        }));

        let on_progress = get(&options, "on_progress");
        if !on_progress.is_null() {
            options.insert(
                "on_progress",
                wrap_on_progress(on_progress, Arc::downgrade(&state)),
            );
        }
        let mut request_options = PhpArray::new();
        request_options.insert("buffer", Value::Bool(false));
        let response = client.request(method, url, union(&request_options, &options))?;
        {
            let mut s = state.lock().unwrap_or_else(PoisonError::into_inner);
            s.client = Some(client);
            s.response = response;
            s.passthru = passthru;
            if let Some(user_data) = options.get(&Key::from("user_data")) {
                s.info.insert("user_data", user_data.clone());
            }
            if let Some(max_duration) = options.get(&Key::from("max_duration")) {
                s.info.insert("max_duration", max_duration.clone());
            }
        }

        Ok(Arc::new_cyclic(|this| Self {
            this: this.clone(),
            state,
            destructed: Arc::new(AtomicBool::new(false)),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn arc(&self) -> Arc<Self> {
        self.this.upgrade().unwrap_or_else(|| self.twin())
    }

    /// A second handle on the same state, for code that needs an `Arc`
    /// once the last one is gone (the destructor).
    fn twin(&self) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            state: Arc::clone(&self.state),
            destructed: Arc::clone(&self.destructed),
        })
    }

    fn response(&self) -> Response {
        Arc::clone(&self.lock().response)
    }

    fn client(&self) -> Option<Arc<dyn HttpClientInterface>> {
        self.lock().client.clone()
    }

    fn has_passthru(&self) -> bool {
        self.lock().passthru.is_some()
    }

    fn offset(&self) -> i64 {
        self.lock().offset
    }

    fn info_error(&self) -> Option<PhpString> {
        let error = get(&self.lock().info, "error");
        match error {
            Value::Null => None,
            other => Some(other.to_php_string().unwrap_or_default()),
        }
    }

    /// `$this->initializer` as PHP's closure runs it.
    fn initializer(response: &Arc<Self>, timeout: Option<f64>) -> Result<bool> {
        let mut response = Arc::clone(response);
        if response.lock().should_buffer.is_null() {
            return Ok(false);
        }

        'outer: loop {
            for item in Self::stream(vec![Arc::clone(&response)], timeout, None) {
                let (_, chunk) = item?;
                if chunk.is_timeout()? {
                    let target = if response.has_passthru() {
                        Some(Arc::clone(&response))
                    } else {
                        Self::find_inner_passthru(&response)
                    };
                    if let Some(target) = target {
                        response = target;
                        // Timeouts thrown during initialization are transport errors
                        let error = Arc::new(ErrorChunk::error(
                            response.offset(),
                            Exception::transport(chunk.get_error().unwrap_or_default()),
                        ));
                        let Some(client) = response.client() else {
                            return Ok(false);
                        };
                        for item in Self::passthru_generator(client, &response, error) {
                            let (_, chunk) = item?;
                            if chunk.is_first()? {
                                return Ok(false);
                            }
                        }

                        continue 'outer;
                    }
                }

                if chunk.is_first()? {
                    return Ok(false);
                }
            }

            return Ok(false);
        }
    }

    /// `getStatusCode()`.
    ///
    /// # Errors
    ///
    /// What the initialization throws.
    pub fn status_code(self: &Arc<Self>) -> Result<i64> {
        if self.lock().initializer {
            transport::initialize(self)?;
        }

        self.response().get_status_code()
    }

    /// `getHeaders($throw)`.
    ///
    /// # Errors
    ///
    /// What the initialization throws, or an HTTP exception.
    pub fn headers(self: &Arc<Self>, throw: bool) -> Result<PhpArray> {
        if self.lock().initializer {
            transport::initialize(self)?;
        }

        let headers = self.response().get_headers(false)?;

        if throw {
            transport::check_status_code(self)?;
        }

        Ok(headers)
    }

    /// `getInfo($type)`.
    pub fn info(&self, info_type: Option<&str>) -> Value {
        let (info, response) = {
            let state = self.lock();
            (state.info.clone(), Arc::clone(&state.response))
        };
        let debug = || {
            let mut debug: Vec<u8> = Vec::new();
            if let Value::Array(previous) = get(&info, "previous_info") {
                for entry in previous.values() {
                    if let Value::Array(entry) = entry
                        && let Some(d) = entry.get(&Key::from("debug"))
                    {
                        debug.extend_from_slice(d.to_php_string().unwrap_or_default().as_bytes());
                    }
                }
            }
            debug.extend_from_slice(
                response
                    .get_info(Some("debug"))
                    .to_php_string()
                    .unwrap_or_default()
                    .as_bytes(),
            );
            Value::String(PhpString::from(debug))
        };

        match info_type {
            Some("debug") => debug(),
            Some(name) => match get(&info, name) {
                Value::Null => response.get_info(Some(name)),
                value => value,
            },
            None => {
                let inner = match response.get_info(None) {
                    Value::Array(inner) => inner,
                    _ => PhpArray::new(),
                };
                let mut all = union(&info, &inner);
                all.insert("debug", debug());
                Value::Array(all)
            }
        }
    }

    /// `toStream($throw)`.
    ///
    /// # Errors
    ///
    /// With `throw`, what `getHeaders(true)` throws.
    pub fn stream_resource(self: &Arc<Self>, throw: bool) -> Result<ResponseResource> {
        if throw {
            // Ensure headers arrived
            self.headers(true)?;
        }

        let streamed = Arc::clone(self);
        let mut stream = StreamWrapper::open(
            Arc::clone(self) as Response,
            Box::new(move |timeout| {
                Box::new(Self::stream(vec![Arc::clone(&streamed)], timeout, None))
            }),
        );
        let state = Arc::downgrade(&self.state);
        stream.wrapper_mut().bind_handles(Box::new(move || {
            state.upgrade().and_then(|state| {
                state
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .content
                    .clone()
            })
        }));

        Ok(stream)
    }

    /// `cancel()`.
    pub fn cancel_response(&self) {
        let (client, passthru) = {
            let mut state = self.lock();
            if get(&state.info, "canceled").is_truthy() {
                return;
            }

            state.info.insert("canceled", Value::Bool(true));
            state
                .info
                .insert("error", Value::from("Response has been canceled."));
            (state.client.take(), state.passthru.is_some())
        };
        self.close();

        if !passthru {
            return;
        }

        let Some(client) = client else {
            return;
        };
        let mut failed = false;
        for item in Self::passthru_generator(client, &self.arc(), Arc::new(DataChunk::last(0))) {
            if item.is_err() {
                // ignore any errors when canceling
                failed = true;
                break;
            }
        }

        if !failed {
            self.lock().passthru = None;
        }
    }

    /// `__destruct()`: what PHP does when the last reference goes away.
    ///
    /// # Errors
    ///
    /// The HTTP exception PHP's destructor throws.
    pub fn do_destruct(self: &Arc<Self>) -> Result<()> {
        let mut http_exception = None;

        if self.lock().initializer && self.info(Some("error")).is_null() {
            if self.lock().has_thrown {
                // Ensure the wrapped response cannot throw on destruct either: an error was already thrown
                self.response().cancel();
            } else {
                let result = transport::initialize(self).and_then(|()| self.headers(true));
                match result {
                    Err(e)
                        if e.is_a(
                            "Symfony\\Contracts\\HttpClient\\Exception\\HttpExceptionInterface",
                        ) =>
                    {
                        http_exception = Some(e);
                    }
                    Err(e) => return Err(e),
                    Ok(_) => {}
                }
            }
        }

        if self.has_passthru() && self.info(Some("error")).is_null() {
            self.lock().info.insert("canceled", Value::Bool(true));

            if let Some(client) = self.client() {
                for item in Self::passthru_generator(client, self, Arc::new(DataChunk::last(0))) {
                    match item {
                        // ignore any errors when destructing
                        Err(e)
                            if e.is_a(
                                "Symfony\\Contracts\\HttpClient\\Exception\\ExceptionInterface",
                            ) =>
                        {
                            break;
                        }
                        Err(e) => return Err(e),
                        Ok(_) => {}
                    }
                }
            }
        }

        match http_exception {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// `AsyncResponse::stream($responses, $timeout, $class)`.
    pub fn stream(
        responses: Vec<Arc<Self>>,
        timeout: Option<f64>,
        class: Option<String>,
    ) -> Generator<Item> {
        Generator::new(
            move |co| async move { Self::stream_body(&co, responses, timeout, class).await },
        )
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one PHP generator, kept whole to follow upstream"
    )]
    async fn stream_body(
        co: &Co<Item>,
        responses: Vec<Arc<Self>>,
        timeout: Option<f64>,
        class: Option<String>,
    ) -> Result<()> {
        let class = class.unwrap_or_else(|| CLASS.to_owned());
        let mut responses = responses;
        while !responses.is_empty() {
            let mut wrapped_responses: Vec<Response> = Vec::new();
            let async_map: AsyncMap = Mutex::new(Vec::new());
            let mut client: Option<Arc<dyn HttpClientInterface>> = None;

            for r in &responses {
                if let Some(e) = r.info_error() {
                    let chunk = Arc::new(ErrorChunk::error(r.offset(), Exception::transport(e)));
                    co.yield_((r.handle(), Arc::clone(&chunk) as Chunk)).await;
                    if !chunk.did_throw(None) {
                        return Err(chunk.exception());
                    }
                    continue;
                }

                let r_client = r.client();
                match (&client, r_client) {
                    (None, r_client) => client = r_client,
                    (Some(c), Some(r_client)) if Arc::ptr_eq(c, &r_client) => {}
                    _ => {
                        return Err(Exception::transport(
                            "Cannot stream AsyncResponse objects with many clients.",
                        ));
                    }
                }

                let inner = r.response();
                map_insert(&async_map, Arc::clone(&inner), Arc::clone(r));
                wrapped_responses.push(inner);

                if r.lock().stream.is_some() {
                    let response = r.response();
                    Self::passthru_stream(
                        co,
                        &r.handle(),
                        &response,
                        r,
                        Some(&async_map),
                        Some(Arc::new(DataChunk::last(0))),
                    )
                    .await?;

                    if !map_contains(&async_map, &response) {
                        wrapped_responses.pop();
                    }

                    let current = r.response();
                    if !same(&current, &response) && !map_contains(&async_map, &current) {
                        map_insert(&async_map, Arc::clone(&current), Arc::clone(r));
                        wrapped_responses.push(current);
                    }
                }
            }

            let Some(client) = client else {
                return Ok(());
            };
            if wrapped_responses.is_empty() {
                return Ok(());
            }

            let mut last: Option<(Arc<Self>, Response, Chunk)> = None;
            for item in client.stream(wrapped_responses, timeout) {
                let (response, chunk) = item?;
                let Some(r) = map_get(&async_map, &response) else {
                    return Err(Exception::other(
                        "UnexpectedValueException",
                        "Object not found.",
                    ));
                };
                last = Some((Arc::clone(&r), Arc::clone(&response), Arc::clone(&chunk)));

                if chunk.get_error().is_none() {
                    if chunk.is_first()? {
                        // Ensure no exception is thrown on destruct for the wrapped response
                        r.response().get_status_code()?;
                    } else {
                        let (offset, has_content) = {
                            let state = r.lock();
                            (state.offset, state.content.is_some())
                        };
                        if 0 == offset && !has_content && chunk.is_last()? {
                            r.lock().content = stream::fopen(b"php://memory", b"w+").ok().flatten();
                        }
                    }
                }

                if chunk.get_error().is_some() {
                    // no-op
                } else if chunk.is_first()? {
                    r.lock().yielded = Some(Yielded::First);
                } else if r.lock().yielded.is_none() && chunk.get_informational_status()?.is_none()
                {
                    return Err(logic(format!(
                        "Instance of \"{}\" is already consumed and cannot be managed by \"{class}\". A decorated client should not call any of the response's methods in its \"request()\" method.",
                        debug_type(&response)
                    )));
                }

                let mut inner_r = None;
                if !r.has_passthru() {
                    if chunk.get_error().is_some() {
                        inner_r = Self::find_inner_passthru(&r);
                    }
                    if inner_r.is_none() {
                        let once = Arc::clone(&chunk);
                        r.lock().stream = Some(Box::new(Generator::new(move |co| async move {
                            co.yield_(once).await;
                            Ok(())
                        })));
                        Self::passthru_stream(
                            co,
                            &r.handle(),
                            &response,
                            &r,
                            Some(&async_map),
                            None,
                        )
                        .await?;

                        continue;
                    }
                }

                let inner_r = inner_r.unwrap_or_else(|| Arc::clone(&r));
                if let Some(inner_client) = inner_r.client() {
                    let yielded = Self::passthru(
                        co,
                        &r.handle(),
                        inner_client,
                        &inner_r,
                        Arc::clone(&chunk),
                        Some(&async_map),
                    )
                    .await?;
                    // PHP's inner loop reuses `$chunk`.
                    if let (Some(yielded), Some((_, _, chunk))) = (yielded, &mut last) {
                        *chunk = yielded;
                    }
                }

                if !same(&inner_r.response(), &response) {
                    {
                        let mut state = inner_r.lock();
                        if !state.should_buffer.is_null() {
                            // nothing was ever yielded for the previous response: the new one didn't start yet
                            state.yielded = None;
                        }
                    }

                    if map_contains(&async_map, &response) {
                        break;
                    }
                }
            }

            let Some((r, response, chunk)) = last else {
                if map_lock(&async_map)
                    .iter()
                    .all(|(_, r)| r.client().is_none())
                {
                    // No chunk is yielded for responses canceled while streaming, e.g. from the "on_progress" callback
                    return Ok(());
                }
                return Err(logic(
                    "The client is not compliant with HttpClientInterface: its \"stream()\" method didn't yield any chunks when it should have.",
                ));
            };
            if chunk.get_error().is_none() && chunk.is_last()? {
                r.lock().yielded = Some(Yielded::Last);
            }
            if chunk.get_error().is_none()
                && Some(Yielded::Last) != r.lock().yielded
                && same(&r.response(), &response)
                && r.client().is_some()
            {
                return Err(logic(
                    "A chunk passthru must yield an \"isLast()\" chunk before ending a stream.",
                ));
            }

            responses = map_lock(&async_map)
                .iter()
                .filter(|(_, r)| r.client().is_some())
                .map(|(_, r)| Arc::clone(r))
                .collect();
        }

        Ok(())
    }

    /// `self::passthru(...)` as a generator of its own, for the
    /// initializer, `cancel()` and the destructor.
    fn passthru_generator(
        client: Arc<dyn HttpClientInterface>,
        r: &Arc<Self>,
        chunk: Chunk,
    ) -> Generator<Item> {
        let r = Arc::clone(r);
        Generator::new(move |co| async move {
            let key = r.handle();
            Self::passthru(&co, &key, client, &r, chunk, None)
                .await
                .map(drop)
        })
    }

    /// `self::passthru($client, $r, $chunk, $asyncMap)`, with the
    /// last chunk it yielded; its items are
    /// yielded with `key` (PHP's `yield $r => $chunk` of the caller).
    async fn passthru(
        co: &Co<Item>,
        key: &Response,
        client: Arc<dyn HttpClientInterface>,
        r: &Arc<Self>,
        chunk: Chunk,
        async_map: Option<&AsyncMap>,
    ) -> Result<Option<Chunk>> {
        let (response, passthru, context) = {
            let mut state = r.lock();
            state.stream = None;
            let context = AsyncContext::new(
                Arc::clone(&r.state),
                client,
                state.content.clone(),
                state.offset,
            );
            (Arc::clone(&state.response), state.passthru.clone(), context)
        };
        let Some(passthru) = passthru else {
            return Err(Exception::other(
                "Error",
                "Value of type null is not callable",
            ));
        };
        let Some(stream) = passthru(Arc::clone(&chunk), context)? else {
            if same(&r.response(), &response) && (chunk.get_error().is_some() || chunk.is_last()?) {
                return Err(logic("A chunk passthru cannot swallow the last chunk."));
            }

            return Ok(None);
        };

        r.lock().stream = Some(stream);

        Self::passthru_stream(co, key, &response, r, async_map, None).await
    }

    fn find_inner_passthru(response: &Arc<Self>) -> Option<Arc<Self>> {
        let mut inner = response.response();

        while let Ok(r) = Arc::clone(&inner).into_any().downcast::<Self>() {
            if r.has_passthru() {
                return Some(r);
            }

            inner = r.response();
        }

        None
    }

    /// The next item of `$r->stream`: `None` when there is no stream or it
    /// ended (PHP's `valid()` being false).
    fn next_of_stream(r: &Arc<Self>) -> Option<Result<Chunk>> {
        let mut stream = r.lock().stream.take()?;
        let item = stream.next();
        let mut state = r.lock();
        if state.stream.is_none() && item.is_some() {
            state.stream = Some(stream);
        }
        item
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one PHP generator, kept whole to follow upstream"
    )]
    async fn passthru_stream(
        co: &Co<Item>,
        key: &Response,
        response: &Response,
        r: &Arc<Self>,
        async_map: Option<&AsyncMap>,
        chunk: Option<Chunk>,
    ) -> Result<Option<Chunk>> {
        let _ = chunk;
        let mut yielded = None;
        loop {
            let mut chunk: Chunk = match Self::next_of_stream(r) {
                None => {
                    r.lock().stream = None;
                    break;
                }
                Some(Err(e)) => {
                    map_remove(async_map, response);
                    let inner = {
                        let mut state = r.lock();
                        state.stream = None;
                        state
                            .info
                            .insert("error", Value::String(e.message().clone()));
                        Arc::clone(&state.response)
                    };
                    inner.cancel();

                    let chunk = Arc::new(ErrorChunk::error(r.offset(), e));
                    co.yield_((Arc::clone(key), Arc::clone(&chunk) as Chunk))
                        .await;
                    yielded = Some(Arc::clone(&chunk) as Chunk);
                    if !chunk.did_throw(None) {
                        return Err(chunk.exception());
                    }
                    break;
                }
                Some(Ok(chunk)) => chunk,
            };

            let mut content = PhpString::default();
            if chunk.get_error().is_some() {
                // no-op
            } else if chunk.is_first()? {
                let e = r.open_buffer()?;

                co.yield_((Arc::clone(key), Arc::clone(&chunk))).await;
                yielded = Some(Arc::clone(&chunk));

                if r.lock().initializer && r.info(Some("error")).is_null() {
                    // Ensure the HTTP status code is always checked
                    r.headers(true)?;
                }

                let Some(e) = e else {
                    continue;
                };

                r.response().cancel();
                chunk = Arc::new(ErrorChunk::error(r.offset(), e));
            } else {
                content = chunk.get_content()?;
                if !content.as_bytes().is_empty() {
                    let (should_buffer, buffer) = {
                        let state = r.lock();
                        (state.should_buffer.clone(), state.content.clone())
                    };
                    if !should_buffer.is_null() {
                        return Err(logic(
                            "A chunk passthru must yield an \"isFirst()\" chunk before any content chunk.",
                        ));
                    }

                    if let Some(buffer) = buffer {
                        let written = stream::fwrite(&buffer, content.as_bytes())
                            .ok()
                            .flatten()
                            .unwrap_or(0);
                        if usize::try_from(written).ok() != Some(content.as_bytes().len()) {
                            let error = Arc::new(ErrorChunk::error(
                                r.offset(),
                                Exception::transport(format!(
                                    "Failed writing {} bytes to the response buffer.",
                                    content.as_bytes().len()
                                )),
                            ));
                            r.lock().info.insert(
                                "error",
                                Value::String(error.get_error().unwrap_or_default()),
                            );
                            r.response().cancel();
                            chunk = error;
                        }
                    }
                }
            }

            let mut stream = None;
            if chunk.get_error().is_some() || chunk.is_last()? {
                stream = r.lock().stream.take();
                map_remove(async_map, response);
            }

            if chunk.get_error().is_none() {
                r.lock().offset += i64::try_from(content.as_bytes().len()).unwrap_or(i64::MAX);

                co.yield_((Arc::clone(key), Arc::clone(&chunk))).await;
                yielded = Some(Arc::clone(&chunk));

                if !chunk.is_last()? {
                    continue;
                }

                if let Some(mut stream) = stream {
                    match stream.next() {
                        Some(Ok(_)) => {
                            return Err(logic(
                                "A chunk passthru cannot yield after an \"isLast()\" chunk.",
                            ));
                        }
                        Some(Err(e)) => return Err(e),
                        None => {}
                    }
                }

                r.lock().passthru = None;
            } else {
                let error_chunk: Chunk =
                    if let Some(error) = chunk.as_any().downcast_ref::<ErrorChunk>() {
                        error.did_throw(Some(false));
                        Arc::clone(&chunk)
                    } else {
                        match chunk.is_timeout() {
                            Ok(true) => Arc::new(ErrorChunk::timeout(
                                chunk.get_offset(),
                                chunk.get_error().unwrap_or_default(),
                            )),
                            Ok(false) => Arc::new(ErrorChunk::timeout(chunk.get_offset(), "1")),
                            Err(e) => Arc::new(ErrorChunk::error(chunk.get_offset(), e)),
                        }
                    };

                r.lock().has_thrown = true;

                co.yield_((Arc::clone(key), Arc::clone(&error_chunk))).await;
                yielded = Some(Arc::clone(&error_chunk));
                if let Some(error) = error_chunk.as_any().downcast_ref::<ErrorChunk>()
                    && !error.did_throw(None)
                {
                    return Err(error.exception());
                }
            }

            break;
        }

        Ok(yielded)
    }

    /// `openBuffer()`: the error the `buffer` closure threw, if any.
    fn open_buffer(self: &Arc<Self>) -> Result<Option<Exception>> {
        let should_buffer = {
            let mut state = self.lock();
            if state.should_buffer.is_null() {
                return Err(logic(
                    "A chunk passthru cannot yield more than one \"isFirst()\" chunk.",
                ));
            }
            std::mem::take(&mut state.should_buffer)
        };

        let mut error = None;
        let mut should_buffer = should_buffer;

        if callback::is_callable(&should_buffer) {
            let result = (|| -> Result<Value> {
                let headers = self.headers(false)?;
                let value = callback::call(&should_buffer, &[Value::Array(headers)])?;

                if let Value::String(e) = self.response().get_info(Some("error")) {
                    return Err(Exception::transport(e));
                }
                Ok(value)
            })();
            match result {
                Ok(value) => should_buffer = value,
                Err(e) => {
                    self.lock()
                        .info
                        .insert("error", Value::String(e.message().clone()));
                    self.response().cancel();
                    error = Some(e);
                }
            }
        }

        match should_buffer {
            Value::Bool(true) => {
                self.lock().content = stream::fopen(b"php://temp", b"w+").ok().flatten();
            }
            Value::Resource(resource) => self.lock().content = Some(resource),
            _ => {}
        }

        Ok(error)
    }

    fn close(&self) {
        self.response().cancel();
    }
}

impl CommonResponse for AsyncResponse {
    fn handle(&self) -> Response {
        self.arc()
    }

    fn has_initializer(&self) -> bool {
        self.lock().initializer
    }

    fn clear_initializer(&self) {
        self.lock().initializer = false;
    }

    fn run_initializer(response: &Arc<Self>) -> Result<bool> {
        Self::initializer(response, Some(-0.0))
    }

    fn stream_one(response: &Arc<Self>, timeout: Option<f64>) -> ResponseStream {
        Box::new(Self::stream(vec![Arc::clone(response)], timeout, None))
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
        self.info(Some(name))
    }

    fn set_error(&self, message: PhpString) {
        self.lock().info.insert("error", Value::String(message));
    }

    fn close_response(&self) {
        self.close();
    }
}

impl ResponseInterface for AsyncResponse {
    fn get_status_code(&self) -> Result<i64> {
        self.arc().status_code()
    }

    fn get_headers(&self, throw: bool) -> Result<PhpArray> {
        self.arc().headers(throw)
    }

    fn get_content(&self, throw: bool) -> Result<PhpString> {
        transport::get_content(&self.arc(), throw)
    }

    fn to_array(&self, throw: bool) -> Result<PhpArray> {
        transport::to_array(&self.arc(), throw)
    }

    fn cancel(&self) {
        self.cancel_response();
    }

    fn get_info(&self, info_type: Option<&str>) -> Value {
        self.info(info_type)
    }

    fn destruct(self: Arc<Self>) -> Result<()> {
        self.do_destruct()
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }

    fn to_stream(self: Arc<Self>, throw: bool) -> Option<Result<ResponseResource>> {
        Some(self.stream_resource(throw))
    }
}

impl Drop for AsyncResponse {
    fn drop(&mut self) {
        if self.destructed.swap(true, Ordering::SeqCst) {
            return;
        }
        let twin = self.twin();
        drop(twin.do_destruct());
        // PHP's garbage collector frees the cycles a passthru makes
        // through its context.
        let mut state = self.lock();
        state.stream = None;
        state.passthru = None;
    }
}

/// The wrapped response before the client gave it.
#[derive(Debug)]
struct Placeholder;

impl ResponseInterface for Placeholder {
    fn get_status_code(&self) -> Result<i64> {
        Ok(0)
    }

    fn get_headers(&self, _throw: bool) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn get_content(&self, _throw: bool) -> Result<PhpString> {
        Ok(PhpString::default())
    }

    fn to_array(&self, _throw: bool) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn cancel(&self) {}

    fn get_info(&self, _info_type: Option<&str>) -> Value {
        Value::Null
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }
}

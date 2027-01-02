//! Port of Symfony\Component\HttpClient\Response\NativeResponse.php: the
//! response of `NativeHttpClient`, read from an `http://` stream.
//!
//! PHP's canary, which drops the response from its client's state when the
//! response is closed or destroyed, is [`NativeResponse::canary`], run by
//! `close()` and by `Drop`. PHP's destructor also sends a request nobody
//! read and checks its status; `Drop` does the same on a twin of the
//! response (Rust drops it without an `Arc`), but cannot throw, so the
//! error it would throw is lost.
//!
//! Upstream: symfony/http-client Response/NativeResponse.php

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock};

use crate::callback::Callback;
use crate::chunk::DataChunk;
use crate::contracts::{Response, ResponseInterface};
use crate::exception::{Exception, Result};
use crate::http_client_trait::UrlParts;
use crate::internal::client_state::{Activity, Multi};
use crate::internal::dechunker::Dechunker;
use crate::internal::http_wrapper::{self, Failure, HttpContext, HttpStream};
use crate::internal::native_client_state::NativeClientState;
use crate::native_http_client::{
    OnProgress, Progress, RedirectResolver, Resolver, implode_url, notification, url_host,
};
use crate::response::stream_wrapper::ResponseResource;
use crate::response::transport::{
    self, Core, Group, Inflate, TransportResponse, TransportStream, now,
};

/// PHP's `(int) $context`: a resource id.
static NEXT_ID: AtomicI64 = AtomicI64::new(1);

/// The fields of `NativeResponse`.
#[expect(clippy::struct_excessive_bools, reason = "the response's state flags")]
struct Fields {
    /// `$context`, until the request is open.
    context: Option<HttpContext>,
    /// The context's `protocol_version` as PHP shows it in `debug`.
    protocol: String,
    /// `$resolver`, until the request is open.
    resolver: Option<Resolver>,
    /// `$onProgress`.
    on_progress: Option<Arc<OnProgress>>,
    /// `$remaining`: `None` until the headers arrived, `-1` for a chunked
    /// body, `-2` for a body that ends with the connection.
    remaining: Option<i64>,
    /// `$dechunker`: `None` once the response is closed.
    dechunker: Option<Dechunker>,
    /// `$handle`; taken out while a read runs.
    handle: Option<HttpStream>,
    /// `$url`.
    url: String,
    /// The host of the open handle (`$openHandles[$id][6]`).
    host: Option<String>,
    /// Whether the canary still has its canceller.
    canary: bool,
    /// Whether `close()` ran (a read in progress then drops its stream).
    closed: bool,
    /// `$finalInfo`.
    final_info: Option<PhpArray>,
    /// Set on the twin `Drop` makes, which must not make another one.
    destructing: bool,
}

/// `NativeResponse`.
pub struct NativeResponse {
    this: Weak<Self>,
    core: Mutex<Core>,
    multi: Arc<NativeClientState>,
    id: i64,
    /// `$pauseExpiry`.
    pause_expiry: Arc<Mutex<f64>>,
    fields: Mutex<Fields>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl NativeResponse {
    /// `new NativeResponse($multi, $context, $url, $options, $info,
    /// $resolver, $onProgress)`.
    #[expect(clippy::too_many_arguments, reason = "PHP's constructor")]
    pub(crate) fn new(
        multi: Arc<NativeClientState>,
        context: HttpContext,
        protocol: String,
        url: &UrlParts,
        options: &PhpArray,
        mut info: PhpArray,
        resolver: Resolver,
        on_progress: Option<Arc<OnProgress>>,
    ) -> Arc<Self> {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let option = |name: &str| options.get(&Key::from(name)).cloned().unwrap_or_default();

        let mut core = Core {
            id: Some(id),
            timeout: php2rs_compatibility_tools::value::numeric::float_cast(&option("timeout")),
            initializer: true,
            ..Core::default()
        };
        let accept_encoding = matches!(
            option("normalized_headers"),
            Value::Array(headers) if headers.contains_key(&Key::from("accept-encoding"))
        );
        core.inflate = if accept_encoding {
            Inflate::Off
        } else {
            Inflate::Allowed
        };
        core.should_buffer = match option("buffer") {
            Value::Null => Value::Bool(true),
            other => other,
        };

        info.insert("original_url", Value::String(url.implode().into()));
        info.insert("user_data", option("user_data"));
        info.insert("max_duration", option("max_duration"));
        info.insert("max_connect_duration", option("max_connect_duration"));
        multi.lock().response_count += 1;

        let pause_expiry = Arc::clone(&core.pause_expiry);
        let handler_expiry = Arc::clone(&pause_expiry);
        info.insert(
            "pause_handler",
            Callback::object(move |arguments| {
                let duration = arguments
                    .first()
                    .map_or(0.0, php2rs_compatibility_tools::value::numeric::float_cast);
                let mut expiry = lock(&handler_expiry);
                *expiry = if 0.0 < duration {
                    now() + duration
                } else {
                    expiry.min(now())
                };
                Ok(Value::Null)
            }),
        );
        core.info = info;

        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            core: Mutex::new(core),
            multi,
            id,
            pause_expiry,
            fields: Mutex::new(Fields {
                context: Some(context),
                protocol,
                resolver: Some(resolver),
                on_progress,
                remaining: None,
                dechunker: Some(Dechunker::new()),
                handle: None,
                url: String::from_utf8_lossy(&url.implode()).into_owned(),
                host: None,
                canary: true,
                closed: false,
                final_info: None,
                destructing: false,
            }),
        })
    }

    fn arc(&self) -> Arc<Self> {
        self.this
            .upgrade()
            .unwrap_or_else(|| unreachable!("a response method runs on a live response"))
    }

    fn fields(&self) -> MutexGuard<'_, Fields> {
        lock(&self.fields)
    }

    /// `NativeResponse::stream($responses, $timeout)`.
    pub fn stream(responses: Vec<Arc<Self>>, timeout: Option<f64>) -> TransportStream<Self> {
        TransportStream::new(responses, timeout)
    }

    /// The canceller of `$canary`: the response leaves its client's open
    /// handles and activity lists.
    fn canary(&self) {
        let host = {
            let mut fields = self.fields();
            if !fields.canary {
                return;
            }
            fields.canary = false;
            fields.host.take()
        };
        {
            let mut native = self.multi.lock();
            let was_open = native.open_handles.iter().any(|(j, _)| *j == self.id);
            native.open_handles.retain(|(j, _)| *j != self.id);
            if was_open
                && let Some(host) = host
                && let Some(count) = native.hosts.get_mut(&host)
            {
                *count -= 1;
                if 0 >= *count {
                    native.hosts.remove(&host);
                }
            }
        }
        let mut multi = self.multi.multi.lock();
        multi.open_handles.remove(&self.id);
        multi.handles_activity.remove(&self.id);
        multi.streaming_responses.remove(&self.id);
    }

    /// `open()`: sends the request, follows redirects, and reads the
    /// headers; a blocking call.
    #[expect(clippy::too_many_lines, reason = "one PHP method")]
    fn open(&self) {
        let (resolver, context, on_progress, protocol) = {
            let mut fields = self.fields();
            (
                fields.resolver.take(),
                fields.context.take(),
                fields.on_progress.clone(),
                fields.protocol.clone(),
            )
        };
        let (Some(resolver), Some(mut context)) = (resolver, context) else {
            return;
        };

        let start_time = clock::microtime();
        lock(&self.core)
            .info
            .insert("start_time", Value::Float(start_time));

        let result: Result<HttpStream> = (|| {
            let (mut redirect, mut url): (RedirectResolver, String) =
                resolver.resolve(&self.multi, &mut context, &self.core)?;

            let max_duration_expiry = lock(&self.core).max_duration_expiry;
            if 0.0 != max_duration_expiry {
                context.timeout = context.timeout.min(max_duration_expiry - now()).max(0.001);
            }

            loop {
                {
                    let mut core = lock(&self.core);
                    let info = &mut core.info;
                    let (line, target) = if let Some(proxy) = &context.proxy {
                        (
                            format!("* Establish HTTP proxy tunnel to {proxy}\n").into_bytes(),
                            url.clone().into_bytes(),
                        )
                    } else {
                        let ip = info
                            .get(&Key::from("primary_ip"))
                            .cloned()
                            .unwrap_or_default();
                        let line = [b"*   Trying ".as_slice(), &bytes(&ip), b"...\n"].concat();
                        let parts = match info.get(&Key::from("url")) {
                            Some(Value::Array(parts)) => UrlParts::from_array(parts),
                            _ => UrlParts::default(),
                        };
                        let target = [
                            parts.path.unwrap_or_default(),
                            parts.query.unwrap_or_default(),
                        ]
                        .concat();
                        (line, target)
                    };
                    let mut debug =
                        bytes(&info.get(&Key::from("debug")).cloned().unwrap_or_default());
                    debug.extend_from_slice(&line);
                    info.insert("debug", Value::String(debug.into()));

                    let mut request_header = [
                        b"> ".as_slice(),
                        context.method.as_bytes(),
                        b" ",
                        &target,
                        b" HTTP/",
                        protocol.as_bytes(),
                        b" \r\n",
                    ]
                    .concat();
                    request_header.extend_from_slice(&context.header.join(b"\r\n".as_slice()));
                    request_header.extend_from_slice(b"\r\n\r\n");
                    info.insert("request_header", Value::String(request_header.into()));
                }

                // Send request and follow redirects when needed
                let mut notify = |event| notification(&self.core, on_progress.as_deref(), event);
                let mut handle = http_wrapper::open(&url, &context, &mut notify).map_err(
                    |failure| match failure {
                        // The error handler throws with the first warning
                        Failure::Warning(warning) => Exception::transport(warning.first()),
                        Failure::Thrown(thrown) => Exception::from(*thrown),
                        Failure::Callback(e) => e,
                    },
                )?;

                let location = {
                    let mut core = lock(&self.core);
                    let core = &mut *core;
                    let mut debug = bytes(
                        &core
                            .info
                            .get(&Key::from("debug"))
                            .cloned()
                            .unwrap_or_default(),
                    );
                    transport::add_response_headers_debug(
                        &handle.wrapper_data,
                        &mut core.info,
                        &mut core.headers,
                        &mut debug,
                    );
                    // The wrapper skips one informational response at most
                    while (100..200).contains(&core.http_code()) && 101 != core.http_code() {
                        let response_headers = handle.read_head_lines();
                        if response_headers.is_empty() {
                            break;
                        }
                        transport::add_response_headers_debug(
                            &response_headers,
                            &mut core.info,
                            &mut core.headers,
                            &mut debug,
                        );
                    }
                    core.info.insert("debug", Value::String(debug.into()));
                    match core.headers.get(&Key::from("location")) {
                        Some(Value::Array(values)) => values.values().next().map(bytes),
                        _ => None,
                    }
                };

                // The connection can close or time out before the end of the headers
                if handle.eof() {
                    return Err(transport::connection_closed(&TransportResponse::url(self)));
                }
                if handle.timed_out() {
                    return Err(Exception::transport(transport::idle_timeout_message(
                        &TransportResponse::url(self),
                    )));
                }

                match redirect.resolve(
                    &self.multi,
                    location.as_deref(),
                    &mut context,
                    &self.core,
                )? {
                    None => return Ok(handle),
                    Some(next) => url = next,
                }
                handle.close();
            }
        })();

        {
            let mut core = lock(&self.core);
            let elapsed = clock::microtime() - start_time;
            core.info.insert("pretransfer_time", Value::Float(elapsed));
            core.info.insert("total_time", Value::Float(elapsed));
        }

        let handle = match result {
            Ok(handle) => handle,
            Err(e) => {
                self.close();
                self.multi.multi.push(self.id, Activity::End(Some(e)));
                return;
            }
        };

        if context.ssl.capture_peer_cert_chain
            && let Some(chain) = &handle.peer_certificate_chain
        {
            let chain = PhpArray::list(chain.iter().map(|der| Value::String(der.clone().into())));
            lock(&self.core)
                .info
                .insert("peer_certificate_chain", Value::Array(chain));
        }

        let (remaining, redirect_url) = {
            let core = lock(&self.core);
            let first = |name: &str| match core.headers.get(&Key::from(name)) {
                Some(Value::Array(values)) => values.values().next().cloned(),
                _ => None,
            };
            let remaining = if "HEAD" == context.method || matches!(core.http_code(), 204 | 304) {
                0
            } else if first("transfer-encoding")
                .is_some_and(|v| bytes(&v).eq_ignore_ascii_case(b"chunked"))
            {
                // Transfer-Encoding overrides Content-Length, see RFC 9112 section 6.3
                -1
            } else if let Some(length) = first("content-length") {
                php2rs_compatibility_tools::value::numeric::int_cast(&length)
            } else {
                -2
            };
            (remaining, core.info("redirect_url"))
        };
        {
            let mut fields = self.fields();
            fields.remaining = Some(remaining);
            fields.handle = Some(handle);
        }

        self.multi.multi.lock().handles_activity.insert(
            self.id,
            [Activity::Chunk(Arc::new(DataChunk::first(0)))].into(),
        );

        let url = if redirect_url.is_null() {
            self.fields().url.clone().into_bytes()
        } else {
            bytes(&redirect_url)
        };
        let host = url_host(&url).unwrap_or_default();
        self.multi.multi.lock().last_timeout = None;
        {
            let mut native = self.multi.lock();
            let weak = self.this.clone();
            if let Some(entry) = native.open_handles.iter_mut().find(|(j, _)| *j == self.id) {
                entry.1 = weak;
            } else {
                native.open_handles.push((self.id, weak));
            }
            *native.hosts.entry(host.clone()).or_insert(0) += 1;
        }
        self.multi.multi.lock().open_handles.insert(self.id);
        self.fields().host = Some(host);
    }

    /// The first loop of `perform()`: reads every open handle.
    #[expect(clippy::too_many_lines, reason = "one PHP loop")]
    fn perform_open(native: &NativeClientState) {
        let multi = &native.multi;
        let handles = native.lock().open_handles.clone();
        for (i, weak) in handles {
            let Some(response) = weak.upgrade() else {
                continue;
            };
            {
                let pause_expiry = *lock(&response.pause_expiry);
                if 0.0 != pause_expiry && now() < pause_expiry {
                    continue;
                }
            }

            let (handle, remaining, on_progress) = {
                let mut fields = response.fields();
                (
                    fields.handle.take(),
                    fields.remaining.unwrap_or(0),
                    fields.on_progress.clone(),
                )
            };
            let Some(mut handle) = handle else {
                continue;
            };
            let mut remaining = remaining;
            let mut has_activity = false;
            let mut progress_active = on_progress.is_some();
            let mut error: Option<Exception> = None;

            // Read incoming buffer and dechunk it when needed
            if 0 != remaining && !multi.lock().is_full(i) {
                let length = if 0 > remaining {
                    16372
                } else {
                    usize::try_from(remaining).unwrap_or(usize::MAX).min(16372)
                };
                let mut notify =
                    |event| notification(&response.core, on_progress.as_deref(), event);
                match handle.read(length, &mut notify) {
                    Ok(data) if !data.is_empty() => {
                        native.lock().sleep = false;
                        let data = if -1 == remaining {
                            response
                                .fields()
                                .dechunker
                                .as_mut()
                                .map_or_else(|| Ok(Vec::new()), |d| d.dechunk(&data))
                        } else {
                            remaining -= i64::try_from(data.len()).unwrap_or(i64::MAX);
                            Ok(data)
                        };
                        match data {
                            Ok(data) => {
                                has_activity = true;
                                if !data.is_empty() {
                                    multi.push(i, Activity::Data(data));
                                }
                            }
                            Err(e) => {
                                error = Some(e);
                                progress_active = false;
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        error = Some(e);
                        progress_active = false;
                    }
                }
            }

            if !has_activity
                && progress_active
                && let Some(on_progress) = &on_progress
            {
                // Notify the progress callback so that it can e.g. cancel
                // the request if the stream is inactive for too long
                set_total_time(&response.core);
                if let Err(e) = on_progress.call(&response.core, Progress::None) {
                    error = Some(e);
                }
            }

            if response.fields().closed {
                handle.close();
                continue;
            }

            if error.is_some() || 0 == remaining || handle.eof() {
                // Stream completed
                {
                    let mut core = lock(&response.core);
                    let start = php2rs_compatibility_tools::value::numeric::float_cast(
                        &core.info("start_time"),
                    );
                    let total = clock::microtime() - start;
                    core.info.insert("total_time", Value::Float(total));
                    if 0.0
                        == php2rs_compatibility_tools::value::numeric::float_cast(
                            &core.info("starttransfer_time"),
                        )
                    {
                        core.info.insert("starttransfer_time", Value::Float(total));
                    }
                }

                if progress_active
                    && (has_activity || 0 != remaining)
                    && let Some(on_progress) = &on_progress
                    && let Err(e) = on_progress.call(&response.core, Progress::Completed)
                {
                    error = Some(e);
                }

                if error.is_none() {
                    let finished = response
                        .fields()
                        .dechunker
                        .as_ref()
                        .is_none_or(Dechunker::is_finished);
                    if 0 < remaining {
                        error = Some(Exception::transport(format!(
                            "Transfer closed with {remaining} bytes remaining to read."
                        )));
                    } else if -1 == remaining && !finished {
                        error = Some(Exception::transport(
                            "Transfer closed with outstanding data remaining from chunked response.",
                        ));
                    } else {
                        let trailers = if -1 == remaining {
                            response
                                .fields()
                                .dechunker
                                .as_ref()
                                .map_or_default(|d| d.get_trailers().clone())
                        } else {
                            PhpArray::new()
                        };
                        lock(&response.core)
                            .info
                            .insert("trailers", Value::Array(trailers));
                    }
                }

                multi.push(i, Activity::End(error));
                let host = response.fields().host.take();
                {
                    let mut fields = native.lock();
                    if let Some(host) = host
                        && let Some(count) = fields.hosts.get_mut(&host)
                    {
                        *count -= 1;
                        if 0 >= *count {
                            fields.hosts.remove(&host);
                        }
                    }
                    fields.open_handles.retain(|(j, _)| *j != i);
                    fields.sleep = false;
                }
                multi.lock().open_handles.remove(&i);
            }

            let mut fields = response.fields();
            fields.remaining = Some(remaining);
            fields.handle = Some(handle);
        }
    }

    /// `getInfo()` without `$type`.
    fn info(&self) -> PhpArray {
        let mut fields = self.fields();
        if let Some(info) = &fields.final_info {
            return info.clone();
        }
        let mut info = lock(&self.core).info.clone();
        let url = implode_url(&info.get(&Key::from("url")).cloned().unwrap_or_default());
        info.insert("url", Value::String(url.into()));
        info.remove(&Key::from("size_body"));
        info.remove(&Key::from("request_header"));
        if fields.dechunker.is_none() {
            fields.final_info = Some(info.clone());
        }
        info
    }
}

fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_default(|s| s.as_bytes().to_vec())
}

fn set_total_time(core: &Mutex<Core>) {
    let mut core = lock(core);
    let start = php2rs_compatibility_tools::value::numeric::float_cast(&core.info("start_time"));
    core.info
        .insert("total_time", Value::Float(clock::microtime() - start));
}

impl TransportResponse for NativeResponse {
    fn core(&self) -> &Mutex<Core> {
        &self.core
    }

    fn handle(&self) -> Response {
        self.arc()
    }

    fn initializer(&self) -> bool {
        self.fields().remaining.is_none()
    }

    fn url(&self) -> Value {
        Value::String(implode_url(&lock(&self.core).info("url")).into())
    }

    fn schedule(response: &Arc<Self>, running: &mut Vec<Group<Self>>) -> Result<()> {
        let multi = &response.multi.multi;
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

        if response.fields().dechunker.is_none() {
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
        let native = Arc::clone(&first.multi);
        multi.set_streaming(responses);
        Self::perform_open(&native);

        let mut max_hosts = native.lock().max_host_connections;

        for (i, response) in responses {
            {
                let fields = response.fields();
                if fields.remaining.is_some() || fields.dechunker.is_none() {
                    continue;
                }
            }
            let host = url_host(response.fields().url.as_bytes()).unwrap_or_default();
            let open_count = native.lock().hosts.get(&host).copied().unwrap_or(0);

            if 0 != max_hosts && *lock(&response.pause_expiry) <= now() && max_hosts > open_count {
                // Open the next pending request - this is a blocking operation so we do only one of them
                response.open();
                native.lock().sleep = false;
                Self::perform_open(&native);
                max_hosts = 0;
            } else {
                // Create empty open handles to tell we still have pending requests
                multi.lock().open_handles.insert(*i);
            }
        }
    }

    fn select(_multi: &Multi, responses: &[(i64, Arc<Self>)], timeout: f64) -> i32 {
        let Some((_, first)) = responses.first() else {
            return -1;
        };
        let native = Arc::clone(&first.multi);
        {
            let mut fields = native.lock();
            fields.sleep = !fields.sleep;
            if !fields.sleep {
                return -1;
            }
        }

        let mut timeout = timeout.max(0.0);
        let mut handles = Vec::new();
        let open = native.lock().open_handles.clone();
        // The empty open handles of perform(): the requests that wait to be opened
        let waiting = responses
            .iter()
            .filter(|(id, _)| open.iter().all(|(j, _)| j != id))
            .map(|(_, response)| Arc::clone(response))
            .filter(|response| response.fields().remaining.is_none());
        let open = open.iter().filter_map(|(_, weak)| weak.upgrade());
        for response in open.chain(waiting) {
            let pause_expiry = *lock(&response.pause_expiry);
            let now = now();
            if 0.0 != pause_expiry && now < pause_expiry {
                timeout = timeout.min(pause_expiry - now);
            } else if response.fields().handle.is_some()
                && !native.multi.lock().is_full(response.id)
            {
                handles.push(response);
            }
        }

        if handles.is_empty() {
            std::thread::sleep(std::time::Duration::from_secs_f64(timeout.min(3600.0)));
            return 0;
        }

        // stream_select(): poll the streams until one can be read.
        let deadline = now() + timeout;
        loop {
            let ready = handles
                .iter()
                .filter(|r| r.fields().handle.as_mut().is_some_and(HttpStream::ready))
                .count();
            if 0 < ready {
                return i32::try_from(ready).unwrap_or(i32::MAX);
            }
            let left = deadline - now();
            if 0.0 >= left {
                return 0;
            }
            std::thread::sleep(std::time::Duration::from_secs_f64(left.min(0.0005)));
        }
    }

    fn close(&self) {
        self.canary();
        let handle = {
            let mut fields = self.fields();
            fields.closed = true;
            fields.dechunker = None;
            fields.on_progress = None;
            fields.handle.take()
        };
        if let Some(handle) = handle {
            handle.close();
        }
        lock(&self.core).inflate = Inflate::Off;
    }
}

impl ResponseInterface for NativeResponse {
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

impl fmt::Debug for NativeResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Symfony\\Component\\HttpClient\\Response\\NativeResponse")
    }
}

impl Drop for NativeResponse {
    fn drop(&mut self) {
        let fields = self
            .fields
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        let core = self.core.get_mut().unwrap_or_else(PoisonError::into_inner);
        let pending = core.initializer && core.error().is_none() && !core.did_timeout;

        if pending && !fields.destructing {
            // doDestruct() on a twin that owns this response's state.
            let mut fields = std::mem::replace(
                fields,
                Fields {
                    context: None,
                    protocol: String::new(),
                    resolver: None,
                    on_progress: None,
                    remaining: None,
                    dechunker: None,
                    handle: None,
                    url: String::new(),
                    host: None,
                    canary: false,
                    closed: true,
                    final_info: None,
                    destructing: true,
                },
            );
            fields.destructing = true;
            let core = std::mem::take(core);
            let multi = Arc::clone(&self.multi);
            let id = self.id;
            let pause_expiry = Arc::clone(&self.pause_expiry);
            let twin = Arc::new_cyclic(|this| Self {
                this: this.clone(),
                core: Mutex::new(core),
                multi,
                id,
                pause_expiry,
                fields: Mutex::new(fields),
            });
            // A response in the client's lists is the twin now.
            if let Some(entry) = twin
                .multi
                .lock()
                .open_handles
                .iter_mut()
                .find(|(j, _)| *j == id)
            {
                entry.1 = Arc::downgrade(&twin);
            }
            // PHP throws this from the destructor; Rust cannot.
            drop(transport::do_destruct(&twin));
            // The twin's own drop runs the canary and counts the response.
            return;
        }

        self.canary();
        let mut native = self.multi.lock();
        // Clear the DNS cache when all requests completed
        native.response_count -= 1;
        if 0 >= native.response_count {
            native.response_count = 0;
            native.dns_cache.clear();
        }
    }
}

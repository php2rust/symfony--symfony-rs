//! Port of Symfony\Component\HttpClient\TraceableHttpClient.php: a
//! decorator that records each request, its info and its body, and times it
//! with a stopwatch.
//!
//! PHP's traced request holds references to the info the `on_progress`
//! wrapper writes and to the content the response reads; here they are
//! shared cells, read when [`TraceableHttpClient::get_traced_requests`]
//! builds the arrays. The traced requests are shared by clones, as PHP's
//! `\ArrayObject` is.
//!
//! Upstream: symfony/http-client TraceableHttpClient.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_stopwatch::Stopwatch;

use crate::callback::{self, Callback};
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::Result;
use crate::response::traceable_response::{ContentCell, TraceableResponse};

/// `?\Closure $disabled`: whether tracing is off for now.
pub type Disabled = Arc<dyn Fn() -> bool + Send + Sync>;

/// One traced request.
struct TracedRequest {
    method: String,
    url: Vec<u8>,
    options: PhpArray,
    info: Arc<Mutex<PhpArray>>,
    content: ContentCell,
}

/// `TraceableHttpClient`.
pub struct TraceableHttpClient<C> {
    client: Arc<C>,
    stopwatch: Option<Arc<Stopwatch>>,
    disabled: Option<Disabled>,
    traced_requests: Arc<Mutex<Vec<TracedRequest>>>,
}

impl<C: HttpClientInterface + 'static> TraceableHttpClient<C> {
    /// `new TraceableHttpClient($client, $stopwatch, $disabled)`.
    pub fn new(client: C, stopwatch: Option<Arc<Stopwatch>>, disabled: Option<Disabled>) -> Self {
        Self {
            client: Arc::new(client),
            stopwatch,
            disabled,
            traced_requests: Arc::default(),
        }
    }

    /// `getTracedRequests()`: for each request, its `method`, `url`,
    /// `options`, `info` and `content`.
    pub fn get_traced_requests(&self) -> PhpArray {
        let traced = self
            .traced_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        PhpArray::list(traced.iter().map(|request| {
            let mut array = PhpArray::new();
            array.insert("method", Value::from(request.method.as_str()));
            array.insert("url", Value::String(request.url.as_slice().into()));
            array.insert("options", Value::Array(request.options.clone()));
            let info = request
                .info
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            array.insert("info", Value::Array(info));
            let content = request
                .content
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            array.insert("content", content);
            Value::Array(array)
        }))
    }

    fn inner(&self) -> Arc<dyn HttpClientInterface> {
        Arc::clone(&self.client) as Arc<dyn HttpClientInterface>
    }
}

fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for TraceableHttpClient<C> {
    fn request(&self, method: &str, url: &[u8], mut options: PhpArray) -> Result<Response> {
        if self.disabled.as_ref().is_some_and(|disabled| disabled()) {
            let response = self.client.request(method, url, options)?;
            return Ok(TraceableResponse::new(self.inner(), response, None, None));
        }

        let content: ContentCell = Arc::new(Mutex::new(Value::Null));
        let trace_info = Arc::new(Mutex::new(PhpArray::new()));
        let mut traced_options = options.clone();
        let on_progress = get(&options, "on_progress");

        let trace_content = match get(&options, "extra") {
            Value::Array(extra) => !get(&extra, "trace_content").identical(&Value::Bool(false)),
            _ => true,
        };
        // PHP unsets the reference: the trace keeps null, the response
        // keeps no content.
        let response_content = if trace_content {
            Some(Arc::clone(&content))
        } else {
            traced_options.remove(&Key::from("body"));
            traced_options.remove(&Key::from("json"));
            None
        };
        self.traced_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(TracedRequest {
                method: method.to_owned(),
                url: url.to_vec(),
                options: traced_options,
                info: Arc::clone(&trace_info),
                content,
            });

        options.insert(
            "on_progress",
            Callback::object(move |arguments: &[Value]| {
                if let Some(Value::Array(info)) = arguments.get(2) {
                    *trace_info.lock().unwrap_or_else(PoisonError::into_inner) = info.clone();
                }

                if !on_progress.is_null() {
                    callback::call(&on_progress, arguments)?;
                }

                Ok(Value::Null)
            }),
        );

        let response = self.client.request(method, url, options)?;
        let event = self.stopwatch.as_ref().map(|stopwatch| {
            stopwatch.start(
                &format!("{method} {}", String::from_utf8_lossy(url)),
                Some("http_client"),
            )
        });

        Ok(TraceableResponse::new(
            self.inner(),
            response,
            response_content,
            event,
        ))
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        TraceableResponse::stream(&*self.client, responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options)?),
            stopwatch: self.stopwatch.clone(),
            disabled: self.disabled.clone(),
            traced_requests: Arc::clone(&self.traced_requests),
        })
    }

    fn reset(&self) {
        self.client.reset();

        self.traced_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

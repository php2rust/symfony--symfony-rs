//! Port of Symfony\Component\HttpClient\Response\TraceableResponse.php: the
//! response of `TraceableHttpClient`, which keeps the body it read for the
//! trace and times the response with a stopwatch event.
//!
//! PHP's `$content` is a reference into the traced request; here it is a
//! shared cell, `None` standing for PHP's `false` (content not traced).
//! The destructor calls the wrapped response's `__destruct()` and stops the
//! event; when Rust drops the response, what that destructor throws is
//! lost, as an exception thrown from a PHP destructor during shutdown is
//! ([`TraceableResponse::destruct`] gives it).
//!
//! Upstream: symfony/http-client Response/TraceableResponse.php

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_stopwatch::StopwatchEvent;

use crate::chunk::ErrorChunk;
use crate::contracts::{Chunk, HttpClientInterface, Response, ResponseInterface, ResponseStream};
use crate::exception::{Exception, Kind, Result};
use crate::response::stream_wrapper::{ResponseResource, StreamWrapper};

const CLIENT_CLASS: &str = "Symfony\\Component\\HttpClient\\TraceableHttpClient";
const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// The traced content: `null` until the body was read, then the body or
/// the decoded array.
pub type ContentCell = Arc<Mutex<Value>>;

/// `TraceableResponse`.
pub struct TraceableResponse {
    this: Weak<Self>,
    client: Arc<dyn HttpClientInterface>,
    response: Response,
    content: Option<ContentCell>,
    event: Option<StopwatchEvent>,
    destructed: AtomicBool,
}

impl fmt::Debug for TraceableResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Symfony\\Component\\HttpClient\\Response\\TraceableResponse")
    }
}

impl TraceableResponse {
    /// `new TraceableResponse($client, $response, $content, $event)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        response: Response,
        content: Option<ContentCell>,
        event: Option<StopwatchEvent>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            client,
            response,
            content,
            event,
            destructed: AtomicBool::new(false),
        })
    }

    fn handle(&self) -> Response {
        match self.this.upgrade() {
            Some(this) => this,
            None => Arc::clone(&self.response),
        }
    }

    /// The wrapped response.
    pub fn response(&self) -> &Response {
        &self.response
    }

    /// `$content`, unless it is `false`: the content is not traced.
    fn traced_content(&self) -> Option<&ContentCell> {
        self.content.as_ref().filter(|cell| {
            !cell
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .identical(&Value::Bool(false))
        })
    }

    fn lap(&self) {
        if let Some(event) = &self.event
            && event.is_started()
        {
            let _ = event.lap();
        }
    }

    fn stop(&self) {
        if let Some(event) = &self.event
            && event.is_started()
        {
            let _ = event.stop();
        }
    }

    /// What PHP does when the last reference goes away: the wrapped
    /// response's destructor, unless something else still uses it (e.g. a
    /// stream), then the event stopped.
    ///
    /// # Errors
    ///
    /// What the wrapped response's destructor throws.
    pub fn destruct(&self) -> Result<()> {
        if self.destructed.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let result = if 1 == Arc::strong_count(&self.response) {
            Arc::clone(&self.response).destruct()
        } else {
            Ok(())
        };
        self.stop();
        result
    }

    /// `checkStatusCode($code)`.
    fn check_status_code(&self, code: i64) -> Result<()> {
        let kind = if 500 <= code {
            Kind::Server
        } else if 400 <= code {
            Kind::Client
        } else if 300 <= code {
            Kind::Redirection
        } else {
            return Ok(());
        };
        let error_body = || {
            self.get_content(false)
                .map_or_else(|_| Vec::new(), |content| content.as_bytes().to_vec())
        };
        Err(Exception::http(kind, self.handle(), Some(&error_body)))
    }

    /// The `finally` of `getContent()` and `toArray()`: the event stopped,
    /// then the status checked when asked.
    fn finish<T>(&self, result: Result<T>, throw: bool) -> Result<T> {
        self.stop();
        if throw {
            let code = self.response.get_status_code()?;
            self.check_status_code(code)?;
        }
        result
    }

    /// `TraceableResponse::stream($client, $responses, $timeout)`.
    pub fn stream(
        client: &dyn HttpClientInterface,
        responses: Vec<Response>,
        timeout: Option<f64>,
    ) -> ResponseStream {
        let mut traceable_map: Vec<(Response, Arc<Self>)> = Vec::with_capacity(responses.len());
        for r in responses {
            // A response's `Debug` is its class name.
            let given = format!("{r:?}");
            let Ok(r) = r.into_any().downcast::<Self>() else {
                let error = Exception::other(
                    "TypeError",
                    format!(
                        "\"{CLIENT_CLASS}::stream()\" expects parameter 1 to be an iterable of TraceableResponse objects, \"{given}\" given."
                    ),
                );
                return Box::new(std::iter::once(Err(error)));
            };

            if let Some(event) = &r.event
                && !event.is_started()
            {
                event.start();
            }
            traceable_map.push((Arc::clone(&r.response), r));
        }

        let wrapped_responses = traceable_map.iter().map(|(r, _)| Arc::clone(r)).collect();
        let inner = client.stream(wrapped_responses, timeout);

        Box::new(inner.map(move |item| {
            let (r, mut chunk) = item?;
            let Some((_, traceable)) = traceable_map
                .iter()
                .find(|(wrapped, _)| Arc::ptr_eq(wrapped, &r))
            else {
                return Ok((r, chunk));
            };
            if let Some(event) = &traceable.event
                && event.is_started()
            {
                match last_or_lap(&chunk) {
                    Ok(true) => {
                        let _ = event.lap();
                    }
                    Ok(false) => {
                        let _ = event.stop();
                    }
                    Err(e) if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) => {
                        let _ = event.stop();
                        if let Some(error) = chunk.as_any().downcast_ref::<ErrorChunk>() {
                            error.did_throw(Some(false));
                        } else {
                            chunk = Arc::new(ErrorChunk::error(chunk.get_offset(), e));
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
            let traceable: Response = Arc::clone(traceable) as Response;
            Ok((traceable, chunk))
        }))
    }
}

/// `$chunk->isTimeout() || !$chunk->isLast()`: whether the event laps
/// (else it stops).
fn last_or_lap(chunk: &Chunk) -> Result<bool> {
    Ok(chunk.is_timeout()? || !chunk.is_last()?)
}

impl Drop for TraceableResponse {
    fn drop(&mut self) {
        drop(self.destruct());
    }
}

impl ResponseInterface for TraceableResponse {
    fn get_status_code(&self) -> Result<i64> {
        let result = self.response.get_status_code();
        self.lap();
        result
    }

    fn get_headers(&self, throw: bool) -> Result<PhpArray> {
        let result = self.response.get_headers(throw);
        self.lap();
        result
    }

    fn get_content(&self, throw: bool) -> Result<PhpString> {
        let result = match self.traced_content() {
            None => self.response.get_content(throw),
            Some(cell) => self.response.get_content(false).inspect(|content| {
                *cell.lock().unwrap_or_else(PoisonError::into_inner) =
                    Value::String(content.clone());
            }),
        };
        self.finish(result, throw)
    }

    fn to_array(&self, throw: bool) -> Result<PhpArray> {
        let result = match self.traced_content() {
            None => self.response.to_array(throw),
            Some(cell) => self.response.to_array(false).inspect(|array| {
                *cell.lock().unwrap_or_else(PoisonError::into_inner) = Value::Array(array.clone());
            }),
        };
        self.finish(result, throw)
    }

    fn cancel(&self) {
        self.response.cancel();

        self.stop();
    }

    fn get_info(&self, info_type: Option<&str>) -> Value {
        self.response.get_info(info_type)
    }

    fn destruct(self: Arc<Self>) -> Result<()> {
        Self::destruct(&self)
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn std::any::Any + Send + Sync> {
        self
    }

    fn to_stream(self: Arc<Self>, throw: bool) -> Option<Result<ResponseResource>> {
        if throw {
            // Ensure headers arrived
            if let Err(e) = self.response.get_headers(true) {
                return Some(Err(e));
            }
        }

        if let Some(stream) = Arc::clone(&self.response).to_stream(false) {
            return Some(stream);
        }

        Some(StreamWrapper::create_resource(
            Arc::clone(&self.response),
            Some(Arc::clone(&self.client)),
        ))
    }
}

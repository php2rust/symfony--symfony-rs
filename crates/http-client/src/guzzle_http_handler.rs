//! Port of GuzzleHttpHandler.php: a Guzzle handler that uses an
//! [`HttpClientInterface`] as its transport.
//!
//! [`GuzzleHttpHandler::invoke`] is the handler's `__invoke()`: it takes a
//! Guzzle request (the `guzzle-psr7` type) and Guzzle's request options as
//! a PHP array, and gives a pending Guzzle promise. Waiting on any promise
//! drives `stream()` over all the requests in flight.
//!
//! The values a promise or a callback gets are PHP objects, as in PHP: a
//! response is the value that [`guzzle::php::response_value()`] gives, the `on_stats` statistics are a
//! [`TransferStatsObject`] and a `sink` stream is a [`StreamObject`].
//! Guzzle's exceptions are `guzzle::exception::TransferException` objects;
//! this component's exceptions are [`Exception`] objects.
//!
//! Upstream: symfony/http-client GuzzleHttpHandler.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::{fmt, fs, thread, time};

use guzzle::exception::{NetworkClass, ResponseClass, TransferClass, TransferException};
use guzzle::redirect_middleware::RedirectMiddleware;
use guzzle::{TransferStats, php as guzzle_php};
use guzzle_promises::exception::{Exception as PromiseException, from_thrown};
use guzzle_promises::promise_interface::{PromiseInterface, PromiseRef, State, thunk};
use guzzle_promises::{Promise, Throws, task_queue, utils as promise_utils};
use guzzle_psr7::utils::{self as psr7_utils, StreamSource};
use guzzle_psr7::{Request, Response as GuzzleResponse, Uri, uri_comparator, uri_resolver};
use php2rs_compatibility_tools::value::numeric::{float_cast, float_to_int, int_cast};
use php2rs_compatibility_tools::value::ops::compare;
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use psr_http_message::{
    MessageInterface, RequestInterface, ResponseInterface as _, Stream as PsrStream, Uri as PsrUri,
    Whence,
};

use crate::callback::{self, Callback};
use crate::contracts::{Chunk, HttpClientInterface, Response};
use crate::exception::{Exception, Result};
use crate::http_client::HttpClient;
use crate::internal::follow_redirects_trait::escape_braces;
use crate::psr18_client::stream_body;

/// `GuzzleHttpHandler::class`.
const CLASS: &str = "Symfony\\Component\\HttpClient\\GuzzleHttpHandler";

/// `TransportExceptionInterface`.
const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// The message of the `RequestException` for a wait from inside a callback.
const WAIT_IN_CALLBACK: &str = "Cannot wait for a response from inside a callback of the same handler; the callback must return before the transfer can progress.";

/// The PHP values of the `CURLOPT_*` and `CURLINFO_*` constants that
/// `applyCurlOptions()` names (PHP's values are libcurl's).
mod curlopt {
    pub const HTTPAUTH: i64 = 107;
    pub const USERPWD: i64 = 10005;
    pub const READDATA: i64 = 10009;
    pub const READFUNCTION: i64 = 20012;
    pub const INFILESIZE: i64 = 14;
    pub const POSTFIELDS: i64 = 10015;
    pub const UPLOAD: i64 = 46;
    pub const POST: i64 = 47;
    pub const PUT: i64 = 54;
    pub const CUSTOMREQUEST: i64 = 10036;
    pub const HTTPGET: i64 = 80;
    pub const NOBODY: i64 = 44;
    pub const HTTPHEADER: i64 = 10023;
    pub const NOSIGNAL: i64 = 99;
    pub const POSTREDIR: i64 = 161;
    pub const NOPROGRESS: i64 = 43;
    pub const PROGRESSFUNCTION: i64 = 20056;
    pub const PRIVATE: i64 = 10103;
    pub const HEADERFUNCTION: i64 = 20079;
    pub const WRITEFUNCTION: i64 = 20011;
    pub const VERBOSE: i64 = 41;
    pub const STDERR: i64 = 10037;
    pub const RETURNTRANSFER: i64 = 19913;
    pub const URL: i64 = 10002;
    pub const FOLLOWLOCATION: i64 = 52;
    pub const HEADER: i64 = 42;
    pub const HTTP_VERSION: i64 = 84;
    pub const PORT: i64 = 3;
    pub const DNS_USE_GLOBAL_CACHE: i64 = 91;
    pub const PROTOCOLS: i64 = 181;
    pub const REDIR_PROTOCOLS: i64 = 182;
    pub const PROTOCOLS_STR: i64 = 10318;
    pub const REDIR_PROTOCOLS_STR: i64 = 10319;
    /// `CURLPROTO_HTTP`.
    pub const PROTO_HTTP: i64 = 1;
    /// `CURLPROTO_HTTPS`.
    pub const PROTO_HTTPS: i64 = 2;
    pub const COOKIEFILE: i64 = 10031;
    pub const CURLINFO_REDIRECT_COUNT: i64 = 2_097_172;
    pub const HTTP09_ALLOWED: i64 = 285;
    pub const HEADEROPT: i64 = 229;
    pub const PINNEDPUBLICKEY: i64 = 10230;
    pub const UNIX_SOCKET_PATH: i64 = 10231;
    pub const CAINFO: i64 = 10065;
    pub const CAPATH: i64 = 10097;
    pub const SSLCERT: i64 = 10025;
    pub const SSLKEY: i64 = 10087;
    /// `CURLOPT_SSLCERTPASSWD`, which is also `CURLOPT_SSLKEYPASSWD`.
    pub const SSLCERTPASSWD: i64 = 10026;
    pub const SSL_CIPHER_LIST: i64 = 10083;
    pub const CERTINFO: i64 = 172;
    pub const PROXY: i64 = 10004;
    pub const NOPROXY: i64 = 10177;
    pub const USERAGENT: i64 = 10018;
    pub const REFERER: i64 = 10016;
    pub const INTERFACE: i64 = 10062;
    pub const SSL_VERIFYPEER: i64 = 64;
    pub const SSL_VERIFYHOST: i64 = 81;
    pub const MAXREDIRS: i64 = 68;
    pub const TIMEOUT: i64 = 13;
    pub const TIMEOUT_MS: i64 = 155;
    pub const CONNECTTIMEOUT: i64 = 78;
    pub const CONNECTTIMEOUT_MS: i64 = 156;

    /// The options `applyCurlOptions()` drops.
    pub const BLOCKED: [i64; 37] = [
        HTTPAUTH,
        USERPWD,
        READDATA,
        READFUNCTION,
        INFILESIZE,
        POSTFIELDS,
        UPLOAD,
        POST,
        PUT,
        CUSTOMREQUEST,
        HTTPGET,
        NOBODY,
        HTTPHEADER,
        NOSIGNAL,
        POSTREDIR,
        NOPROGRESS,
        PROGRESSFUNCTION,
        PRIVATE,
        HEADERFUNCTION,
        WRITEFUNCTION,
        VERBOSE,
        STDERR,
        RETURNTRANSFER,
        URL,
        FOLLOWLOCATION,
        HEADER,
        HTTP_VERSION,
        PORT,
        DNS_USE_GLOBAL_CACHE,
        PROTOCOLS,
        REDIR_PROTOCOLS,
        COOKIEFILE,
        CURLINFO_REDIRECT_COUNT,
        HTTP09_ALLOWED,
        HEADEROPT,
        // Checked by send(), like the "protocols" option.
        PROTOCOLS_STR,
        REDIR_PROTOCOLS_STR,
    ];
}

/// A PSR-7 stream (`Psr\Http\Message\StreamInterface`) as a PHP object.
pub struct StreamObject(pub PsrStream);

impl fmt::Debug for StreamObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StreamObject")
    }
}

impl PhpObject for StreamObject {
    fn class(&self) -> &'static str {
        "GuzzleHttp\\Psr7\\Stream"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == "Psr\\Http\\Message\\StreamInterface"
    }
}

/// `GuzzleHttp\TransferStats` as a PHP object.
pub struct TransferStatsObject(pub TransferStats);

impl fmt::Debug for TransferStatsObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TransferStatsObject")
    }
}

impl PhpObject for TransferStatsObject {
    fn class(&self) -> &'static str {
        "GuzzleHttp\\TransferStats"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl TransferStatsObject {
    /// The statistics a PHP object holds, if it is one.
    pub fn of(value: &Value) -> Option<&TransferStats> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| &object.0)
    }
}

/// `$this->pending[$response]`: the Guzzle request, its options, its
/// promise, and the URI of the first request of its redirects.
#[derive(Clone)]
struct Pending {
    response: Response,
    request: Request,
    options: PhpArray,
    promise: Arc<Promise>,
    origin: Option<PsrUri>,
}

/// `$this->redirects[$psrResponse]`: a redirect response, the URL it
/// redirects to, and the URI of the first request of its redirects.
struct Redirect {
    /// The key of the `\WeakMap`.
    response: Weak<dyn PhpObject>,
    location: Vec<u8>,
    origin: Option<PsrUri>,
}

/// The handler's mutable state.
#[derive(Default)]
struct HandlerState {
    /// `$pending`, in insertion order (`SplObjectStorage`).
    pending: Vec<Pending>,
    /// `$psr7Responses`: each Symfony response with its PSR-7 response
    /// object.
    psr7_responses: Vec<(Response, Value)>,
    redirects: Vec<Redirect>,
    /// `$streaming`.
    streaming: bool,
}

/// `$breakAfter` of `streamPending()`: `false`, `true` or a response.
#[derive(Clone)]
enum BreakAfter {
    /// `false`: run until no response is left.
    Never,
    /// `true`: stop after the chunks at hand.
    Always,
    /// Stop when this response completes.
    Response(Response),
}

impl BreakAfter {
    /// `\in_array($breakAfter, [true, $response], true)`.
    fn matches(&self, response: &Response) -> bool {
        match self {
            Self::Never => false,
            Self::Always => true,
            Self::Response(r) => same(r, response),
        }
    }
}

/// What the loop body of `streamResponses()` does next.
enum Flow {
    /// `continue`.
    Next,
    /// `break`.
    Stop,
}

/// An exception the loop body of `streamResponses()` throws: one it
/// catches, or one that leaves the loop.
enum Caught {
    /// A `TransportExceptionInterface`.
    Transport(Exception),
    /// Any other exception.
    Other(Value),
}

impl From<Exception> for Caught {
    fn from(e: Exception) -> Self {
        if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) {
            Self::Transport(e)
        } else {
            Self::Other(e.into_value())
        }
    }
}

/// `$a === $b` for two responses.
fn same(a: &Response, b: &Response) -> bool {
    Arc::ptr_eq(a, b)
}

/// A php-value exception as a PHP object.
fn thrown(e: Thrown) -> Value {
    from_thrown(e)
}

/// `$array[$key]` when it is set and not null.
fn isset<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key)).filter(|v| !v.is_null())
}

/// `(array) $value`.
fn array_cast(value: &Value) -> PhpArray {
    match value {
        Value::Array(array) => array.clone(),
        Value::Null => PhpArray::new(),
        Value::Object(object) => object.properties(),
        scalar => PhpArray::list([scalar.clone()]),
    }
}

/// `$value < $other` with PHP's comparison.
fn less(value: &Value, other: &Value) -> bool {
    compare(value, other).is_lt()
}

/// `$options['headers']`, made an array if it is not one.
fn with_headers(options: &mut PhpArray, f: impl FnOnce(&mut PhpArray)) {
    let key = Key::from("headers");
    let mut headers = match options.remove(&key) {
        Some(Value::Array(headers)) => headers,
        _ => PhpArray::new(),
    };
    f(&mut headers);
    options.insert(key, Value::Array(headers));
}

/// `GuzzleHttpHandler`: a Guzzle handler over an [`HttpClientInterface`].
#[derive(Clone)]
pub struct GuzzleHttpHandler {
    inner: Arc<Inner>,
}

struct Inner {
    client: Arc<dyn HttpClientInterface>,
    auto_upgrade_http_version: bool,
    state: Mutex<HandlerState>,
}

impl GuzzleHttpHandler {
    /// `new GuzzleHttpHandler($client, $autoUpgradeHttpVersion)`; no
    /// client is `HttpClient::create()`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        client: Option<Arc<dyn HttpClientInterface>>,
        auto_upgrade_http_version: bool,
    ) -> Result<Self> {
        let client = match client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        Ok(Self {
            inner: Arc::new(Inner {
                client,
                auto_upgrade_http_version,
                state: Mutex::new(HandlerState::default()),
            }),
        })
    }

    /// `__invoke($request, $options)`: a pending promise; no I/O happens
    /// here.
    ///
    /// # Errors
    ///
    /// What building the Symfony options throws (reading the request
    /// body), or an `\Error` from the client.
    pub fn invoke(&self, request: &Request, options: &PhpArray) -> Throws<PromiseRef> {
        self.inner.invoke(request, options)
    }

    /// The handler as a PHP callable: the `handler` option of Guzzle's
    /// `Client` and the argument of `HandlerStack::create()`.
    pub fn to_callable(&self) -> Value {
        self.inner.to_callable(Inner::invoke)
    }

    /// `tick($timeout)`: processes the available I/O and runs the queued
    /// tasks.
    ///
    /// # Errors
    ///
    /// What a queued task throws.
    pub fn tick(&self, timeout: f64) -> Throws<()> {
        let queue = promise_utils::queue();
        let inner = Arc::clone(&self.inner);
        queue.add(task_queue::task(move || {
            inner.stream_pending(Some(timeout), &BreakAfter::Always)
        }));
        queue.run()
    }

    /// `execute()`: runs until all the transfers have completed.
    ///
    /// # Errors
    ///
    /// A `\LogicException` from inside a callback of this handler, or what
    /// the loop throws.
    pub fn execute(&self) -> Throws<()> {
        if self.inner.lock().streaming {
            return Err(PromiseException::new(
                "LogicException",
                "Cannot run the event loop from inside a callback of the same handler; the callback must return before transfers can progress.",
            )
            .into_value());
        }
        while !self.inner.lock().pending.is_empty() {
            self.inner.stream_pending(None, &BreakAfter::Never)?;
        }
        Ok(())
    }

    /// The private `buildSymfonyOptions($request, $guzzleOptions)`, which
    /// the tests call through reflection: the Symfony options for a Guzzle
    /// request and its options.
    ///
    /// # Errors
    ///
    /// What reading the request body throws.
    pub fn build_symfony_options(
        &self,
        request: &Request,
        guzzle_options: &PhpArray,
    ) -> Throws<PhpArray> {
        self.inner.build_symfony_options(request, guzzle_options)
    }
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, HandlerState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this->$method(...)` for a method that takes a request and
    /// options.
    fn to_callable(
        self: &Arc<Self>,
        method: fn(&Arc<Self>, &Request, &PhpArray) -> Throws<PromiseRef>,
    ) -> Value {
        let this = Arc::clone(self);
        guzzle_php::callable(move |arguments| {
            let (Some(request), Some(Value::Array(options))) = (
                arguments.first().and_then(guzzle_php::as_request),
                arguments.get(1),
            ) else {
                return Err(PromiseException::new(
                    "TypeError",
                    "GuzzleHttpHandler takes a RequestInterface and an array of options.",
                )
                .into_value());
            };
            Ok(method(&this, request, options)?.to_value())
        })
    }

    fn invoke(self: &Arc<Self>, request: &Request, options: &PhpArray) -> Throws<PromiseRef> {
        if !needs_redirect_middleware(options) {
            return self.send(request, options);
        }
        let middleware = RedirectMiddleware::new(self.to_callable(Self::send));
        let result = middleware.invoke(&guzzle_php::request_value(request.clone()), options)?;
        guzzle_promises::as_promise(&result).ok_or_else(|| {
            PromiseException::new(
                "TypeError",
                "GuzzleHttpHandler::__invoke(): Return value must be of type GuzzleHttp\\Promise\\PromiseInterface",
            )
            .into_value()
        })
    }

    fn send(self: &Arc<Self>, request: &Request, options: &PhpArray) -> Throws<PromiseRef> {
        let is_redirect = isset(options, "__redirect_count").is_some();
        if let Some(protocols) = get_protocols(options, is_redirect) {
            let scheme = request.get_uri().get_scheme();
            if !protocols.iter().any(|p| p.as_slice() == scheme.as_bytes()) {
                let message = [
                    b"The scheme \"".as_slice(),
                    scheme.as_bytes(),
                    b"\" is not allowed by the \"protocols\" or \"curl\" request options.",
                ]
                .concat();
                return Err(TransferException::new(
                    TransferClass::Request,
                    message,
                    request.clone(),
                    0,
                    None,
                )
                .into_value());
            }
        }

        // Guzzle's RedirectMiddleware follows redirects with new requests: credentials must go only to the origin of the first one
        let origin = if is_redirect {
            self.redirect_origin(request)
        } else {
            Some(request.get_uri())
        };
        let is_cross_origin = origin
            .as_ref()
            .is_none_or(|origin| uri_comparator::is_cross_origin(&**origin, &*request.get_uri()));
        let mut options = options.clone();
        if is_cross_origin {
            options.remove(&Key::from("auth"));
        }

        let mut symfony_options = self.build_symfony_options(request, &options)?;

        if is_cross_origin {
            let mut extra = match symfony_options.get(&Key::from("extra")) {
                Some(Value::Array(extra)) => extra.clone(),
                _ => PhpArray::new(),
            };
            extra.insert("skip_default_credentials", Value::Bool(true));
            symfony_options.insert("extra", Value::Array(extra));
        }

        let method = request.get_method();
        let url = request.get_uri().to_php_string();
        let symfony_response = match self.client.request(
            &String::from_utf8_lossy(method.as_bytes()),
            // PSR-7 URIs are not URI templates
            &escape_braces(url.as_bytes()),
            symfony_options,
        ) {
            Ok(response) => response,
            Err(e) if e.is_error() => return Err(e.into_value()),
            Err(e) => {
                // Option validation errors surface here synchronously.
                let p = Promise::pending();
                p.reject(e.into_value())?;
                return Ok(p);
            }
        };

        let wait_fn = {
            let this = Arc::clone(self);
            let request = request.clone();
            let symfony_response = Arc::clone(&symfony_response);
            thunk(move || {
                if this.lock().streaming {
                    return Err(TransferException::new(
                        TransferClass::Request,
                        WAIT_IN_CALLBACK,
                        request.clone(),
                        0,
                        None,
                    )
                    .into_value());
                }
                this.stream_pending(None, &BreakAfter::Response(Arc::clone(&symfony_response)))
            })
        };
        let cancel_fn = {
            let this = Arc::clone(self);
            let symfony_response = Arc::clone(&symfony_response);
            thunk(move || {
                this.take_pending(&symfony_response);
                this.take_psr7_response(&symfony_response);
                symfony_response.cancel();
                Ok(())
            })
        };
        let promise = Promise::new(Some(wait_fn), Some(cancel_fn));

        self.lock().pending.push(Pending {
            response: Arc::clone(&symfony_response),
            request: request.clone(),
            options: options.clone(),
            promise: Arc::clone(&promise),
            origin,
        });

        if let Some(delay) = isset(&options, "delay") {
            pause(&symfony_response, float_cast(delay))?;
        }

        Ok(promise)
    }

    /// `$this->pending[$response]`.
    fn pending_entry(&self, response: &Response) -> Option<Pending> {
        self.lock()
            .pending
            .iter()
            .find(|p| same(&p.response, response))
            .cloned()
    }

    /// `unset($this->pending[$response])`, giving the entry.
    fn take_pending(&self, response: &Response) -> Option<Pending> {
        let mut state = self.lock();
        let index = state
            .pending
            .iter()
            .position(|p| same(&p.response, response))?;
        Some(state.pending.remove(index))
    }

    /// `$this->psr7Responses[$response]`.
    fn psr7_response(&self, response: &Response) -> Option<Value> {
        self.lock()
            .psr7_responses
            .iter()
            .find(|(r, _)| same(r, response))
            .map(|(_, v)| v.clone())
    }

    /// `unset($this->psr7Responses[$response])`, giving the entry.
    fn take_psr7_response(&self, response: &Response) -> Option<Value> {
        let mut state = self.lock();
        let index = state
            .psr7_responses
            .iter()
            .position(|(r, _)| same(r, response))?;
        Some(state.psr7_responses.remove(index).1)
    }

    /// `streamPending($timeout, $breakAfter)`: one pass of I/O over all
    /// the pending responses.
    fn stream_pending(&self, timeout: Option<f64>, break_after: &BreakAfter) -> Throws<()> {
        let responses: Vec<Response> = {
            let mut state = self.lock();
            if state.pending.is_empty() {
                return Ok(());
            }
            if state.streaming {
                // A callback is asking for more I/O while a stream()
                // iterator is suspended. Starting a second one over the
                // same responses would consume them out of band, behind
                // the back of the suspended one. The loop that is already
                // running drives them to completion anyway.
                return Ok(());
            }
            state.streaming = true;
            state
                .pending
                .iter()
                .map(|p| Arc::clone(&p.response))
                .collect()
        };

        let result = self.stream_responses(responses, timeout, break_after);
        self.lock().streaming = false;
        // Run .then() callbacks now that no iterator is alive; they may
        // add entries to $this->pending.
        promise_utils::queue().run()?;
        result
    }

    /// `streamResponses($responses, $timeout, $breakAfter)`.
    fn stream_responses(
        &self,
        responses: Vec<Response>,
        timeout: Option<f64>,
        break_after: &BreakAfter,
    ) -> Throws<()> {
        for item in self.client.stream(responses, timeout) {
            let (response, chunk) = item.map_err(Exception::into_value)?;
            match self.on_chunk(&response, &chunk, break_after) {
                Ok(Flow::Next) => {}
                Ok(Flow::Stop) => break,
                Err(Caught::Transport(e)) => {
                    if self.pending_entry(&response).is_some() {
                        self.reject_response(&response, e)?;
                    } else {
                        self.take_psr7_response(&response);
                    }
                    if break_after.matches(&response) {
                        break;
                    }
                }
                Err(Caught::Other(e)) => return Err(e),
            }
        }
        Ok(())
    }

    /// The body of the `foreach` of `streamResponses()`, inside its `try`.
    fn on_chunk(
        &self,
        response: &Response,
        chunk: &Chunk,
        break_after: &BreakAfter,
    ) -> std::result::Result<Flow, Caught> {
        if chunk.is_timeout()? {
            return Ok(Flow::Next);
        }

        if chunk.is_first()? {
            // Deactivate 4xx/5xx exception throwing for this response;
            // Guzzle's http_errors middleware handles that layer.
            let status = response.get_status_code()?;

            let guzzle_opts = self
                .pending_entry(response)
                .map_or_else(PhpArray::new, |p| p.options);
            let body = sink_stream(isset(&guzzle_opts, "sink")).map_err(Caught::Other)?;
            let headers = response.get_headers(false)?;

            let psr_response = if 600 <= status {
                let mut psr_response = GuzzleResponse::new(
                    567,
                    &headers,
                    Some(StreamSource::Stream(body)),
                    b"1.1",
                    None,
                )
                .map_err(|e| Caught::Other(thrown(e)))?;
                psr_response.set_status_code_unchecked(status);
                psr_response
            } else {
                GuzzleResponse::new(
                    status,
                    &headers,
                    Some(StreamSource::Stream(body)),
                    b"1.1",
                    None,
                )
                .map_err(|e| Caught::Other(thrown(e)))?
            };
            let psr_value = guzzle_php::response_value(psr_response.clone());
            self.lock()
                .psr7_responses
                .push((Arc::clone(response), psr_value.clone()));

            if let Some(on_headers) = isset(&guzzle_opts, "on_headers")
                && let Err(e) = callback::call(on_headers, &[psr_value])
                && let Some(pending) = self.take_pending(response)
            {
                self.take_psr7_response(response);
                let e = create_request_exception(
                    "An error was encountered during the on_headers event",
                    &pending.request,
                    &psr_response,
                    Some(e.into_value()),
                );
                fire_on_stats(
                    &guzzle_opts,
                    &pending.request,
                    Some(&psr_response),
                    Some(e.clone()),
                    response,
                )
                .map_err(Caught::Other)?;
                pending.promise.reject(e).map_err(Caught::Other)?;

                response.cancel();
            }
        }

        let content = chunk.get_content()?;
        if !content.as_bytes().is_empty()
            && let Some(psr_value) = self.psr7_response(response)
            && let Some(psr_response) = guzzle_php::as_response(&psr_value)
        {
            psr_response
                .get_body()
                .write(content.as_bytes())
                .map_err(|e| Caught::Other(thrown(e)))?;
        }

        if !chunk.is_last()? {
            return Ok(if matches!(break_after, BreakAfter::Always) {
                Flow::Stop
            } else {
                Flow::Next
            });
        }
        if self.pending_entry(response).is_none() {
            self.take_psr7_response(response);
        } else {
            self.resolve_response(response).map_err(Caught::Other)?;
        }
        Ok(if break_after.matches(response) {
            Flow::Stop
        } else {
            Flow::Next
        })
    }

    /// `resolveResponse($response)`.
    fn resolve_response(&self, response: &Response) -> Throws<()> {
        let Some(pending) = self.take_pending(response) else {
            return Ok(());
        };
        let Some(psr_value) = self.take_psr7_response(response) else {
            return Ok(());
        };
        let Some(psr_response) = guzzle_php::as_response(&psr_value) else {
            return Ok(());
        };

        if (300..400).contains(&psr_response.get_status_code())
            && psr_response.has_header(b"Location")
            && let Value::Object(object) = &psr_value
            // Guzzle won't follow an invalid location
            && let Ok(location) = Uri::new(psr_response.get_header_line(b"Location").as_bytes())
            && let Ok(location) = uri_resolver::resolve(&pending.request.get_uri(), &location)
        {
            self.lock().redirects.push(Redirect {
                response: Arc::downgrade(object),
                location: location.to_php_string().as_bytes().to_vec(),
                origin: pending.origin.clone(),
            });
        }

        let body = psr_response.get_body();
        if body.is_seekable() {
            // A RuntimeException is ignored.
            let _ = body.seek(0, Whence::Set);
        }

        let reason = isset(&pending.options, "on_trailers").and_then(|on_trailers| {
            let trailers = response.get_info(Some("trailers"));
            if trailers.is_null() {
                return Some(create_request_exception(
                    format!(
                        "Cannot honor the \"on_trailers\" request option: \"{}\" does not expose response trailers.",
                        self.client.class_name()
                    ),
                    &pending.request,
                    psr_response,
                    None,
                ));
            }

            let request = guzzle_php::request_value(pending.request.clone());
            let e = callback::call(on_trailers, &[trailers, psr_value.clone(), request]).err()?;
            Some(create_request_exception(
                "An error was encountered during the on_trailers event",
                &pending.request,
                psr_response,
                Some(e.into_value()),
            ))
        });

        fire_on_stats(
            &pending.options,
            &pending.request,
            Some(psr_response),
            reason.clone(),
            response,
        )?;
        settle(
            &pending.promise,
            reason.map_or_else(|| Ok(psr_value.clone()), Err),
        )
    }

    /// `getRedirectOrigin($request)`: the URI of the first request of the
    /// redirects that led to this request, or `None` when it is unknown.
    fn redirect_origin(&self, request: &Request) -> Option<PsrUri> {
        let url = request.get_uri().to_php_string();
        let mut origin: Option<PsrUri> = None;

        let mut state = self.lock();
        state.redirects.retain(|r| 0 < r.response.strong_count());
        for redirect in &state.redirects {
            if url.as_bytes() != redirect.location {
                continue;
            }

            let redirect_origin = redirect.origin.as_ref()?;
            if origin.as_ref().is_some_and(|origin| {
                uri_comparator::is_cross_origin(&**origin, &**redirect_origin)
            }) {
                return None;
            }

            origin = Some(Arc::clone(redirect_origin));
        }

        origin
    }

    /// `rejectResponse($response, $e)`.
    fn reject_response(&self, response: &Response, e: Exception) -> Throws<()> {
        let Some(pending) = self.take_pending(response) else {
            return Ok(());
        };
        let psr_value = self.take_psr7_response(response);
        let message = e.message().clone();
        let e = e.into_value();

        let reason =
            if let Some(psr_response) = psr_value.as_ref().and_then(guzzle_php::as_response) {
                // Headers were already received: use RequestException so
                // Guzzle middleware (e.g. retry) can distinguish a mid-stream
                // failure from a connection-level one.
                let body = psr_response.get_body();
                if body.is_seekable() {
                    // A RuntimeException is ignored.
                    let _ = body.seek(0, Whence::Set);
                }

                fire_on_stats(
                    &pending.options,
                    &pending.request,
                    Some(psr_response),
                    Some(e.clone()),
                    response,
                )?;
                create_request_exception(message, &pending.request, psr_response, Some(e))
            } else {
                // No headers received: connection-level failure.
                fire_on_stats(
                    &pending.options,
                    &pending.request,
                    None,
                    Some(e.clone()),
                    response,
                )?;
                TransferException::network(
                    NetworkClass::Connect,
                    message,
                    pending.request.clone(),
                    Some(e),
                )
                .into_value()
            };

        settle(&pending.promise, Err(reason))
    }

    /// `buildSymfonyOptions($request, $guzzleOptions)`.
    fn build_symfony_options(
        &self,
        request: &Request,
        guzzle_options: &PhpArray,
    ) -> Throws<PhpArray> {
        let mut options = PhpArray::new();

        options.insert(
            "headers",
            Value::Array(extract_headers(request, guzzle_options)),
        );

        apply_body(request, &mut options)?;
        apply_auth(guzzle_options, &mut options);
        apply_timeouts(guzzle_options, &mut options);
        apply_ssl(guzzle_options, &mut options);
        apply_proxy(request, guzzle_options, &mut options);
        apply_redirects(guzzle_options, &mut options);
        self.apply_misc(request, guzzle_options, &mut options);
        apply_decode_content(guzzle_options, &mut options);
        // The curl extension is always there: CurlHttpClient is ported.
        if let Some(Value::Array(curl)) = isset(guzzle_options, "curl") {
            apply_curl_options(curl, &mut options)?;
        }

        if needs_redirect_middleware(guzzle_options) {
            options.insert("max_redirects", Value::Int(0));
        }

        Ok(options)
    }

    /// `applyMisc($request, $guzzleOptions, $options)`: options that do not
    /// fit a dedicated category.
    fn apply_misc(&self, request: &Request, guzzle_options: &PhpArray, options: &mut PhpArray) {
        // We always drive I/O via stream(), so tell Symfony not to build
        // its own internal buffer - chunks are written directly to the
        // PSR-7 response body stream.
        options.insert("buffer", Value::Bool(false));

        let version = request.get_protocol_version();
        if !self.auto_upgrade_http_version || version.as_bytes() == b"1.0" {
            options.insert("http_version", Value::String(version));
        }

        // progress callback: (dlTotal, dlNow, ulTotal, ulNow) in Guzzle
        // on_progress:       (dlNow, dlTotal, info)           in Symfony
        if let Some(guzzle_progress) = isset(guzzle_options, "progress") {
            let guzzle_progress = guzzle_progress.clone();
            options.insert(
                "on_progress",
                Callback::object(move |arguments| {
                    let argument = |i: usize| arguments.get(i).cloned().unwrap_or_default();
                    let info = match argument(2) {
                        Value::Array(info) => info,
                        _ => PhpArray::new(),
                    };
                    let info_int = |key: &str| isset(&info, key).map_or(0, int_cast);
                    callback::call(
                        &guzzle_progress,
                        &[
                            Value::Int(int_cast(&argument(1))),
                            Value::Int(int_cast(&argument(0))),
                            Value::Int(info_int("upload_content_length").max(0)),
                            Value::Int(info_int("size_upload")),
                        ],
                    )?;
                    Ok(Value::Null)
                }),
            );
        }
    }
}

/// `fireOnStats($options, $request, $psrResponse, $error,
/// $symfonyResponse)`.
fn fire_on_stats(
    options: &PhpArray,
    request: &Request,
    psr_response: Option<&GuzzleResponse>,
    error: Option<Value>,
    symfony_response: &Response,
) -> Throws<()> {
    let Some(on_stats) = isset(options, "on_stats") else {
        return Ok(());
    };

    let handler_stats = match symfony_response.get_info(None) {
        Value::Array(stats) => stats,
        _ => PhpArray::new(),
    };
    let transfer_time = isset(&handler_stats, "total_time").map_or(0.0, float_cast);
    let stats = TransferStats::new(
        request.clone(),
        psr_response.cloned(),
        Some(transfer_time),
        error.unwrap_or_default(),
        handler_stats,
    );
    callback::call(on_stats, &[Value::new_object(TransferStatsObject(stats))])
        .map_err(Exception::into_value)?;
    Ok(())
}

/// `settle($promise, $outcome)`: Guzzle settles the promise itself when a
/// wait callback cannot run, and an `on_stats` callback can do so while
/// the transfer is still tracked here. Settling it again would throw.
fn settle(promise: &Promise, outcome: std::result::Result<Value, Value>) -> Throws<()> {
    if promise.get_state() != State::Pending {
        return Ok(());
    }
    match outcome {
        Ok(value) => promise.resolve(value),
        Err(reason) => promise.reject(reason),
    }
}

/// `createRequestException($message, $guzzleRequest, $psrResponse,
/// $previous)`: Guzzle 8's `ResponseException`.
fn create_request_exception(
    message: impl Into<PhpString>,
    request: &Request,
    psr_response: &GuzzleResponse,
    previous: Option<Value>,
) -> Value {
    TransferException::response(
        ResponseClass::Response,
        message,
        request.clone(),
        psr_response.clone(),
        previous,
    )
    .into_value()
}

/// `Psr7Utils::streamFor(\is_string($sink) ? fopen($sink, 'w+') : ($sink
/// ?? fopen('php://temp', 'r+')))`.
fn sink_stream(sink: Option<&Value>) -> Throws<PsrStream> {
    let open = |path: &[u8], mode: &[u8]| match php2rs_compatibility_tools::value::stream::fopen(
        path, mode,
    ) {
        Ok(Some(resource)) => StreamSource::from(resource),
        _ => StreamSource::Value(Value::Bool(false)),
    };
    let source = match sink {
        None => open(b"php://temp", b"r+"),
        Some(Value::String(path)) => open(path.as_bytes(), b"w+"),
        Some(Value::Object(object)) => match object.downcast_ref::<StreamObject>() {
            Some(stream) => StreamSource::Stream(Arc::clone(&stream.0)),
            None => StreamSource::Value(Value::Object(Arc::clone(object))),
        },
        Some(Value::Resource(resource)) => StreamSource::from(resource.clone()),
        Some(other) => StreamSource::Value(other.clone()),
    };
    psr7_utils::stream_for(source, &PhpArray::new()).map_err(thrown)
}

/// `extractHeaders($request, $guzzleOptions)`: the request's headers with
/// the `headers` option over them.
fn extract_headers(request: &Request, guzzle_options: &PhpArray) -> PhpArray {
    let mut headers = PhpArray::new();
    for (name, values) in request.get_headers() {
        headers.insert(
            Key::from(name),
            Value::Array(PhpArray::list(values.into_iter().map(Value::String))),
        );
    }
    if let Some(Value::Array(option)) = isset(guzzle_options, "headers") {
        for (name, value) in option.iter() {
            headers.insert(name.clone(), Value::Array(array_cast(value)));
        }
    }
    headers
}

/// `$options['headers'][$key][0]`, when set.
fn first_header_value<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    match isset(options, "headers")? {
        Value::Array(headers) => match isset(headers, key)? {
            Value::Array(values) => values.get(&Key::Int(0)).filter(|v| !v.is_null()),
            _ => None,
        },
        _ => None,
    }
}

/// `applyBody($request, $options)`.
fn apply_body(request: &Request, options: &mut PhpArray) -> Throws<()> {
    let body = request.get_body();
    let (key, size) = if let Some(size) = first_header_value(options, "content-length") {
        ("content-length", size.clone())
    } else {
        let size = match first_header_value(options, "Content-Length") {
            Some(size) => size.clone(),
            None => Value::Int(body.get_size().map_err(thrown)?.unwrap_or(-1)),
        };
        ("Content-Length", size)
    };
    if !size.is_truthy() {
        return Ok(());
    }

    // Guzzle asks for a chunked body with this header, it doesn't encode the body
    for name in ["Transfer-Encoding", "transfer-encoding"] {
        if first_header_value(options, name)
            .and_then(Value::to_php_string)
            .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"chunked"))
        {
            with_headers(options, |headers| {
                headers.remove(&Key::from(name));
            });
        }
    }

    if less(&size, &Value::Int(0)) || less(&Value::Int(1 << 21), &size) {
        let length = less(&Value::Int(0), &size).then(|| int_cast(&size));
        options.insert("body", stream_body(body, length));
    } else {
        if body.is_seekable() {
            // A RuntimeException is ignored.
            let _ = body.seek(0, Whence::Set);
        }
        options.insert("body", Value::String(body.get_contents().map_err(thrown)?));
    }

    with_headers(options, |headers| {
        if less(&Value::Int(0), &size) {
            headers.insert(key, Value::Array(PhpArray::list([size])));
        } else {
            headers.remove(&Key::from(key));
        }
    });
    Ok(())
}

/// `applyAuth($guzzleOptions, $options)`: Guzzle's `auth` option.
///
/// Supported forms: `['user', 'pass']` and `['user', 'pass', 'basic']`
/// give `auth_basic`; `['token', '', 'bearer']` and `['token', '',
/// 'token']` give `auth_bearer`; `['user', 'pass', 'ntlm']` gives
/// `auth_ntlm`. Other types, like digest, are ignored.
fn apply_auth(guzzle_options: &PhpArray, options: &mut PhpArray) {
    let Some(Value::Array(auth)) = isset(guzzle_options, "auth") else {
        return;
    };
    if auth.is_empty() {
        return;
    }
    let at = |i: i64| auth.get(&Key::Int(i)).cloned();
    let auth_type = at(2)
        .filter(|v| !v.is_null())
        .and_then(|v| v.to_php_string())
        .map_or_else(|| b"basic".to_vec(), |t| t.as_bytes().to_ascii_lowercase());

    if auth_type == b"basic" {
        let password = at(1)
            .filter(|v| !v.is_null())
            .unwrap_or_else(|| Value::from(""));
        options.insert(
            "auth_basic",
            Value::Array(PhpArray::list([at(0).unwrap_or_default(), password])),
        );
    } else if auth_type == b"bearer" || auth_type == b"token" {
        options.insert("auth_bearer", at(0).unwrap_or_default());
    } else if auth_type == b"ntlm" {
        let mut auth = auth.clone();
        if let Some(last) = auth.last().map(|(k, _)| k.clone()) {
            auth.remove(&last);
        }
        options.insert("auth_ntlm", Value::Array(auth));
    }
}

/// `applyTimeouts($guzzleOptions, $options)`.
fn apply_timeouts(guzzle_options: &PhpArray, options: &mut PhpArray) {
    let positive = |key: &str| {
        let value = isset(guzzle_options, key).cloned().unwrap_or(Value::Int(0));
        less(&Value::Int(0), &value).then(|| Value::Float(float_cast(&value)))
    };
    if let Some(timeout) = positive("timeout") {
        options.insert("max_duration", timeout);
    }
    if let Some(timeout) = positive("read_timeout") {
        options.insert("timeout", timeout);
    }
    if let Some(timeout) = positive("connect_timeout") {
        options.insert("max_connect_duration", timeout);
    }
}

/// `[$a, $b] = $array`.
fn pair(array: &PhpArray) -> (Value, Value) {
    let at = |i: i64| array.get(&Key::Int(i)).cloned().unwrap_or_default();
    (at(0), at(1))
}

/// `applySsl($guzzleOptions, $options)`: Guzzle's `verify`, `cert`,
/// `ssl_key` and `crypto_method`.
fn apply_ssl(guzzle_options: &PhpArray, options: &mut PhpArray) {
    if let Some(verify) = isset(guzzle_options, "verify") {
        match verify {
            Value::Bool(false) => {
                options.insert("verify_peer", Value::Bool(false));
                options.insert("verify_host", Value::Bool(false));
            }
            Value::String(path) => {
                let is_dir = fs::metadata(String::from_utf8_lossy(path.as_bytes()).as_ref())
                    .is_ok_and(|m| m.is_dir());
                options.insert(if is_dir { "capath" } else { "cafile" }, verify.clone());
            }
            _ => {}
        }
    }

    if let Some(cert) = isset(guzzle_options, "cert") {
        if let Value::Array(cert) = cert {
            let (cert_path, cert_pass) = pair(cert);
            options.insert("local_cert", cert_path);
            options.insert("passphrase", cert_pass);
        } else {
            options.insert("local_cert", cert.clone());
        }
    }

    if let Some(key) = isset(guzzle_options, "ssl_key") {
        if let Value::Array(key) = key {
            let (key_path, key_pass) = pair(key);
            options.insert("local_pk", key_path);
            // Do not clobber a passphrase already set by 'cert'.
            if isset(options, "passphrase").is_none() {
                options.insert("passphrase", key_pass);
            }
        } else {
            options.insert("local_pk", key.clone());
        }
    }

    if let Some(crypto_method) = isset(guzzle_options, "crypto_method") {
        options.insert("crypto_method", crypto_method.clone());
    }
}

/// `applyProxy($request, $guzzleOptions, $options)`: a string is the
/// proxy; an array selects the proxy by URI scheme, and its `no` key is
/// `no_proxy`.
fn apply_proxy(request: &Request, guzzle_options: &PhpArray, options: &mut PhpArray) {
    let Some(proxy) = isset(guzzle_options, "proxy") else {
        return;
    };
    let proxy = match proxy {
        Value::String(_) => {
            options.insert("proxy", proxy.clone());
            return;
        }
        Value::Array(proxy) => proxy,
        _ => return,
    };

    let scheme = request.get_uri().get_scheme();
    if let Some(selected) = proxy.get(&Key::from(scheme)).filter(|v| !v.is_null()) {
        options.insert("proxy", selected.clone());
    }

    if let Some(no) = isset(proxy, "no") {
        let hosts: Vec<Vec<u8>> = array_cast(no)
            .values()
            .map(|v| {
                v.to_php_string()
                    .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
            })
            .collect();
        options.insert(
            "no_proxy",
            Value::String(PhpString::from(hosts.join(&b","[..]))),
        );
    }
}

/// `applyRedirects($guzzleOptions, $options)`: `false` gives
/// `max_redirects` 0, `true` keeps Symfony's default, `['max' => N]`
/// gives N.
fn apply_redirects(guzzle_options: &PhpArray, options: &mut PhpArray) {
    let Some(allow_redirects) = isset(guzzle_options, "allow_redirects") else {
        return;
    };
    if !allow_redirects.is_truthy() {
        options.insert("max_redirects", Value::Int(0));
    } else if let Value::Array(allow_redirects) = allow_redirects {
        // 5 matches Guzzle's own default for the 'max' sub-key.
        let max = isset(allow_redirects, "max")
            .cloned()
            .unwrap_or(Value::Int(5));
        options.insert("max_redirects", max);
    }
}

/// The schemes that the client follows redirects to.
const HTTP_SCHEMES: [&[u8]; 2] = [b"http", b"https"];

/// `needsRedirectMiddleware($guzzleOptions)`: whether Guzzle's
/// `RedirectMiddleware` should follow redirects, because Symfony cannot
/// honor some of their options.
fn needs_redirect_middleware(guzzle_options: &PhpArray) -> bool {
    // without the option, the client follows redirects on its own
    let allow_redirects = isset(guzzle_options, "allow_redirects");
    if allow_redirects.is_some_and(|ar| !ar.is_truthy()) {
        return false;
    }
    let lacks_scheme = |protocols: Option<Vec<Vec<u8>>>| {
        protocols.is_some_and(|protocols| {
            HTTP_SCHEMES
                .iter()
                .any(|scheme| !protocols.iter().any(|p| p == scheme))
        })
    };

    if let Some(Value::Array(ar)) = allow_redirects
        && (isset(ar, "on_redirect").is_some()
            || ["strict", "referer", "track_redirects"]
                .iter()
                .any(|name| isset(ar, name).is_some_and(Value::is_truthy))
            || lacks_scheme(isset(ar, "protocols").map(strings)))
    {
        return true;
    }

    lacks_scheme(get_protocols(guzzle_options, true))
}

/// The values of an array, as strings.
fn strings(value: &Value) -> Vec<Vec<u8>> {
    array_cast(value)
        .values()
        .map(|v| v.to_php_string().unwrap_or_default().as_bytes().to_vec())
        .collect()
}

/// `getProtocols($guzzleOptions, $redirect)`: the schemes allowed by the
/// `protocols` option and by `CURLOPT_PROTOCOLS(_STR)`, or `None` when none
/// is set. `CURLOPT_REDIR_PROTOCOLS(_STR)` apply to redirects as well.
fn get_protocols(guzzle_options: &PhpArray, redirect: bool) -> Option<Vec<Vec<u8>>> {
    let defaults = || HTTP_SCHEMES.map(<[u8]>::to_vec).to_vec();
    let mut protocols = isset(guzzle_options, "protocols").map(strings);
    let Some(Value::Array(curl)) = isset(guzzle_options, "curl") else {
        return protocols;
    };
    let names: &[(i64, i64)] = &[
        (curlopt::PROTOCOLS_STR, curlopt::PROTOCOLS),
        (curlopt::REDIR_PROTOCOLS_STR, curlopt::REDIR_PROTOCOLS),
    ];
    let option = |opt: i64| curl.get(&Key::Int(opt)).filter(|v| !v.is_null());

    for (list, mask) in names.iter().take(if redirect { 2 } else { 1 }) {
        if let Some(allowed) = option(*list) {
            let allowed = allowed
                .to_php_string()
                .unwrap_or_default()
                .as_bytes()
                .to_ascii_lowercase();
            if allowed != b"all" {
                protocols
                    .get_or_insert_with(defaults)
                    .retain(|p| allowed.split(|&b| b == b',').any(|a| a == p));
            }
        }
        if let Some(mask) = option(*mask) {
            let mask = int_cast(mask);
            protocols
                .get_or_insert_with(defaults)
                .retain(|protocol| match protocol.as_slice() {
                    b"http" => 0 != mask & curlopt::PROTO_HTTP,
                    b"https" => 0 != mask & curlopt::PROTO_HTTPS,
                    _ => false,
                });
        }
    }

    protocols
}

/// `applyDecodeContent($guzzleOptions, $options)`: `true` or a string
/// removes an explicit `Accept-Encoding`, so Symfony manages the header
/// and decodes; `false` sends `Accept-Encoding: identity` unless one is
/// set.
fn apply_decode_content(guzzle_options: &PhpArray, options: &mut PhpArray) {
    let decode = isset(guzzle_options, "decode_content").is_none_or(Value::is_truthy);
    with_headers(options, |headers| {
        if decode {
            headers.remove(&Key::from("Accept-Encoding"));
            headers.remove(&Key::from("accept-encoding"));
        } else if isset(headers, "Accept-Encoding").is_none()
            && isset(headers, "accept-encoding").is_none()
        {
            headers.insert(
                "Accept-Encoding",
                Value::Array(PhpArray::list([Value::from("identity")])),
            );
        }
    });
}

/// `applyCurlOptions($curlOptions, $options)`: raw cURL options mapped to
/// Symfony options where one is named, dropped where `CurlHttpClient`
/// rejects them or another mapping applies, and passed on in
/// `extra.curl` otherwise.
fn apply_curl_options(curl_options: &PhpArray, options: &mut PhpArray) -> Throws<()> {
    for (opt, value) in curl_options.iter() {
        let opt = match opt {
            Key::Int(opt) => *opt,
            Key::Str(_) => -1,
        };
        if curlopt::BLOCKED.contains(&opt) {
            continue;
        }

        if curlopt::PINNEDPUBLICKEY == opt {
            if let Some(value) = value.to_php_string().filter(|_| !value.is_null()) {
                options.insert("peer_fingerprint", peer_fingerprint(value.as_bytes())?);
            }
            continue;
        }

        // curl reads -1 as "no limit" and Symfony as "no redirects", so 'allow_redirects' decides instead
        if curlopt::MAXREDIRS == opt && less(value, &Value::Int(0)) {
            continue;
        }

        let mut set = |key: &str, value: Value| options.insert(key, value);
        match opt {
            curlopt::UNIX_SOCKET_PATH | curlopt::INTERFACE => set("bindto", value.clone()),
            curlopt::CAINFO => set("cafile", value.clone()),
            curlopt::CAPATH => set("capath", value.clone()),
            curlopt::SSLCERT => set("local_cert", value.clone()),
            curlopt::SSLKEY => set("local_pk", value.clone()),
            curlopt::SSLCERTPASSWD => set("passphrase", value.clone()),
            curlopt::SSL_CIPHER_LIST => set("ciphers", value.clone()),
            curlopt::CERTINFO => set("capture_peer_cert_chain", Value::Bool(value.is_truthy())),
            curlopt::PROXY => set("proxy", value.clone()),
            curlopt::NOPROXY => set("no_proxy", value.clone()),
            curlopt::SSL_VERIFYPEER => set("verify_peer", Value::Bool(value.is_truthy())),
            curlopt::SSL_VERIFYHOST => set("verify_host", Value::Bool(less(&Value::Int(0), value))),
            curlopt::MAXREDIRS => set("max_redirects", value.clone()),
            curlopt::TIMEOUT => set("max_duration", Value::Float(float_cast(value))),
            curlopt::TIMEOUT_MS => set("max_duration", Value::Float(float_cast(value) / 1000.0)),
            curlopt::CONNECTTIMEOUT => {
                set("max_connect_duration", Value::Float(float_cast(value)));
            }
            curlopt::CONNECTTIMEOUT_MS => {
                set(
                    "max_connect_duration",
                    Value::Float(float_cast(value) / 1000.0),
                );
            }
            curlopt::USERAGENT => {
                with_headers(options, |headers| {
                    headers.insert("User-Agent", Value::Array(PhpArray::list([value.clone()])));
                });
            }
            curlopt::REFERER => {
                with_headers(options, |headers| {
                    headers.insert("Referer", Value::Array(PhpArray::list([value.clone()])));
                });
            }
            _ => {
                let key = Key::from("extra");
                let mut extra = match options.get(&key) {
                    Some(Value::Array(extra)) => extra.clone(),
                    _ => PhpArray::new(),
                };
                let curl_key = Key::from("curl");
                let mut curl = match extra.get(&curl_key) {
                    Some(Value::Array(curl)) => curl.clone(),
                    _ => PhpArray::new(),
                };
                curl.insert(Key::Int(opt), value.clone());
                extra.insert(curl_key, Value::Array(curl));
                options.insert(key, Value::Array(extra));
            }
        }
    }
    Ok(())
}

/// The `peer_fingerprint` option for `CURLOPT_PINNEDPUBLICKEY`.
fn peer_fingerprint(pinned: &[u8]) -> Throws<Value> {
    // curl also accepts the path to a public key file, which peer_fingerprint cannot express
    let Some(mut rest) = pinned.strip_prefix(b"sha256//") else {
        return Err(Exception::invalid_argument(format!(
            "{CLASS} supports only \"sha256//\" hashes for CURLOPT_PINNEDPUBLICKEY."
        ))
        .into_value());
    };
    // explode(';sha256//', substr($value, 8))
    let delimiter = b";sha256//";
    let mut pins = PhpArray::new();
    while let Some(at) = rest.windows(delimiter.len()).position(|w| w == delimiter) {
        let _ = pins.push(Value::String(rest[..at].into()));
        rest = &rest[at + delimiter.len()..];
    }
    let _ = pins.push(Value::String(rest.into()));

    Ok(Value::Array(php_array!["pin-sha256" => Value::Array(pins)]))
}

/// The `delay` option: pauses the request for `delay` milliseconds.
fn pause(response: &Response, delay: f64) -> Throws<()> {
    let pause = response.get_info(Some("pause_handler"));
    if callback::is_callable(&pause) {
        callback::call(&pause, &[Value::Float(delay / 1000.0)]).map_err(Exception::into_value)?;
    } else if let Ok(micros) = u64::try_from(float_to_int(delay * 1000.0)) {
        thread::sleep(time::Duration::from_micros(micros));
    }
    Ok(())
}

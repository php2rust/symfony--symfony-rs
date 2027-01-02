//! Port of Symfony\Component\HttpKernel\HttpCache\HttpCache.php and
//! CacheWasLockedException.php: HTTP caching in front of a kernel, as a
//! reverse proxy does (RFC 7234), with ESI or SSI when a surrogate is
//! given.
//!
//! Differences from PHP:
//! - PHP registers a shutdown function that cleans up the store; here the
//!   store's lock files are closed when it is dropped.
//! - A subclass overrides `handle()`, `terminate()` and the protected
//!   methods (`pass()`, `lookup()`, `fetch()`, ...) with an
//!   [`HttpCacheMethods`]; `HttpCache::parent_*()` are the methods of the
//!   class itself. The `HttpCache` of `FrameworkBundle`, which only runs
//!   code before `forward()`, sets a forward hook
//!   ([`HttpCache::set_forward_hook`]).
//! - The kernel is `TerminableInterface` when its
//!   [`HttpKernelInterface::as_terminable_kernel`] says so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//! Partially based on the Rack-Cache library by Ryan Tomayko (MIT).
//!
//! Upstream: symfony/http-kernel HttpCache/HttpCache.php HttpCache/CacheWasLockedException.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Handle, PhpString, Thrown, Value, clock};
use symfony_http_foundation::exception::Class as FoundationClass;
use symfony_http_foundation::header_bag::HeaderValues;
use symfony_http_foundation::request::{ContentValue, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use super::abstract_surrogate::server_with_headers;
use super::http_cache_methods::HttpCacheMethods;
use super::response_cache_strategy_interface::ResponseCacheStrategyInterface;
use super::store_interface::{Lock, StoreInterface};
use super::sub_request_handler;
use super::surrogate_interface::{SurrogateCache, SurrogateInterface};
use crate::controller::ResponseHandle;
use crate::exception::{
    PhpClass, PhpException, REQUEST_EXCEPTION_INTERFACE, Throwable, instance_of,
};
use crate::http_kernel::{HttpKernelInterface, TerminableInterface};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// `CacheWasLockedException`: thrown by `lock()` to unwind back to
/// `handle()`, which tries again.
#[derive(Debug, Clone, Copy, Default)]
pub struct CacheWasLockedException;

impl CacheWasLockedException {
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\HttpCache\\CacheWasLockedException";
}

impl fmt::Display for CacheWasLockedException {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}

impl std::error::Error for CacheWasLockedException {}

/// Whether a cache name is an RFC 9651 token:
/// a letter or `*`, then token characters, `:` or `/`. The `$` of PHP's
/// pattern accepts a last newline.
fn is_token(name: &[u8]) -> bool {
    let name = name.strip_suffix(b"\n").unwrap_or(name);
    name.first()
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'*')
        && name
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b":/!#$%&'*+-.^_`|~".contains(b))
}

/// `trace_level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceLevel {
    None,
    Short,
    Full,
}

/// The constructor's `$options`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's options")]
pub struct Options {
    /// If true, exceptions are thrown when things go wrong. Otherwise, the
    /// cache will try to carry on and deliver a meaningful response.
    pub debug: bool,
    /// May be one of 'none', 'short' and 'full'; `None` is 'full' in
    /// debug, 'none' otherwise.
    pub trace_level: Option<TraceLevel>,
    /// Header name to use for traces.
    pub trace_header: PhpString,
    /// Enables the RFC 9211 `Cache-Status` response header and names this
    /// cache in it: `Symfony` reports `Cache-Status: Symfony; hit;
    /// ttl=60`. The member is appended to any `Cache-Status` header
    /// received from the backend. No header is added when it is `None`.
    pub cache_status: Option<PhpString>,
    /// The number of seconds that a cache entry should be considered fresh
    /// when no explicit freshness information is provided in a response.
    pub default_ttl: i64,
    /// Request headers that make responses private by default.
    pub private_headers: Vec<PhpString>,
    /// Response headers that are never cached.
    pub skip_response_headers: Vec<PhpString>,
    /// Whether the client can force a cache reload (`Cache-Control:
    /// no-cache`).
    pub allow_reload: bool,
    /// Whether the client can force a cache revalidate (`Cache-Control:
    /// max-age=0`).
    pub allow_revalidate: bool,
    /// The default number of seconds a stale response may be served while
    /// it is revalidated.
    pub stale_while_revalidate: i64,
    /// The default number of seconds a stale response may be served when
    /// an error is encountered.
    pub stale_if_error: i64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            debug: false,
            trace_level: None,
            trace_header: PhpString::from("X-Symfony-Cache"),
            cache_status: None,
            default_ttl: 0,
            private_headers: vec![PhpString::from("Authorization"), PhpString::from("Cookie")],
            skip_response_headers: vec![PhpString::from("Set-Cookie")],
            allow_reload: false,
            allow_revalidate: false,
            stale_while_revalidate: 2,
            stale_if_error: 60,
        }
    }
}

#[derive(Default)]
struct State {
    request: Option<RequestHandle>,
    surrogate_cache_strategy: Option<Box<dyn ResponseCacheStrategyInterface>>,
    /// `$this->traces`: events by request, in order.
    traces: Vec<(PhpString, Vec<&'static str>)>,
    /// `$this->forwardedStatuses`: the status code received from the
    /// backend, by trace key.
    forwarded_statuses: HashMap<PhpString, i64>,
    forwarded_request: Option<RequestHandle>,
    backend_request: Option<RequestHandle>,
}

/// What a subclass's `forward()` does before `parent::forward()`.
pub type ForwardHook = Box<dyn Fn(&Arc<HttpCache>) -> Result<(), Throwable> + Send + Sync>;

/// `HttpCache`.
pub struct HttpCache {
    this: Weak<Self>,
    forward_hook: OnceLock<ForwardHook>,
    methods: OnceLock<Arc<dyn HttpCacheMethods>>,
    kernel: Arc<dyn HttpKernelInterface>,
    store: Arc<dyn StoreInterface>,
    surrogate: Option<Arc<dyn SurrogateInterface>>,
    options: Options,
    trace_level: TraceLevel,
    state: Mutex<State>,
}

impl HttpCache {
    pub const BODY_EVAL_BOUNDARY_LENGTH: usize = 24;

    /// `new HttpCache($kernel, $store, $surrogate, $options)`.
    pub fn new(
        kernel: Arc<dyn HttpKernelInterface>,
        store: Arc<dyn StoreInterface>,
        surrogate: Option<Arc<dyn SurrogateInterface>>,
        options: Options,
    ) -> Arc<Self> {
        let trace_level = options.trace_level.unwrap_or(if options.debug {
            TraceLevel::Full
        } else {
            TraceLevel::None
        });
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            forward_hook: OnceLock::new(),
            methods: OnceLock::new(),
            kernel,
            store,
            surrogate,
            options,
            trace_level,
            state: Mutex::new(State::default()),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets what `forward()` does first, as a subclass that overrides it
    /// and then calls `parent::forward()`. Only the first hook is kept.
    pub fn set_forward_hook(&self, hook: ForwardHook) {
        let _ = self.forward_hook.set(hook);
    }

    /// Sets the methods that the subclass of this cache overrides; only the
    /// first call has an effect.
    pub fn set_methods(&self, methods: Arc<dyn HttpCacheMethods>) {
        let _ = self.methods.set(methods);
    }

    /// `$this->options`, with `trace_level` as the constructor set it.
    pub fn get_options(&self) -> Options {
        Options {
            trace_level: Some(self.trace_level),
            ..self.options.clone()
        }
    }

    /// `getStore()`.
    pub fn get_store(&self) -> &Arc<dyn StoreInterface> {
        &self.store
    }

    /// `getTraces()`: the events that took place during processing of the
    /// last request.
    pub fn get_traces(&self) -> Vec<(PhpString, Vec<&'static str>)> {
        self.state().traces.clone()
    }

    fn add_traces(&self, response: &ResponseHandle) -> Result<(), Throwable> {
        let trace_string = match self.trace_level {
            TraceLevel::Full => Some(self.get_log()),
            TraceLevel::Short => self
                .state()
                .traces
                .first()
                .filter(|(key, _)| !key.is_empty() && key.as_bytes() != b"0")
                .map(|(_, traces)| PhpString::from(traces.join("/"))),
            TraceLevel::None => None,
        };

        if let Some(trace_string) = trace_string {
            let header = self.options.trace_header.as_bytes().to_vec();
            response
                .with_mut(|r| {
                    r.headers_mut()
                        .add([(header, HeaderValues::from(trace_string))])
                })
                .map_err(foundation)?;
        }
        Ok(())
    }

    /// `getLog()`: a log message for the events of the last request
    /// processing.
    pub fn get_log(&self) -> PhpString {
        let log: Vec<String> = self
            .state()
            .traces
            .iter()
            .map(|(request, traces)| {
                format!("{}: {}", request.to_string_lossy(), traces.join(", "))
            })
            .collect();
        PhpString::from(log.join("; "))
    }

    /// `getRequest()`: the main request (a clone of it).
    pub fn get_request(&self) -> RequestHandle {
        self.state()
            .request
            .clone()
            .unwrap_or_else(|| Handle::new(Request::default()))
    }

    /// `getKernel()`.
    pub fn get_kernel(&self) -> &Arc<dyn HttpKernelInterface> {
        &self.kernel
    }

    /// `getSurrogate()`.
    pub fn get_surrogate(&self) -> Option<&Arc<dyn SurrogateInterface>> {
        self.surrogate.as_ref()
    }

    /// `handle($request, $type, $catch)`.
    pub fn handle_request(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        // FIXME: catch exceptions and implement a 500 error page here? -> in Varnish, there is a built-in error page mechanism
        if request_type == MAIN_REQUEST {
            let mut state = self.state();
            state.traces.clear();
            state.forwarded_statuses.clear();
            state.forwarded_request = None;
            state.backend_request = None;
            // Keep a clone of the original request for surrogates so they can access it.
            // We must clone here to get a separate instance because the application will modify the request during
            // the application flow (we know it always does because we do ourselves by setting REMOTE_ADDR to 127.0.0.1
            // and adding the X-Forwarded-For header, see HttpCache::forward()).
            state.request = Some(request.deep_clone());
            state.surrogate_cache_strategy = self
                .surrogate
                .as_ref()
                .map(|surrogate| surrogate.create_cache_strategy());
        }

        let key = Self::get_trace_key(request);
        {
            let mut state = self.state();
            match state.traces.iter_mut().find(|(k, _)| *k == key) {
                Some((_, traces)) => traces.clear(),
                None => state.traces.push((key, Vec::new())),
            }
        }

        let response = if !request
            .with_mut(Request::is_method_safe)
            .map_err(foundation)?
        {
            self.invalidate(request, catch)?
        } else if request.with(|r| r.headers().has("expect"))
            || !request
                .with_mut(Request::is_method_cacheable)
                .map_err(foundation)?
        {
            self.pass(request, catch)?
        } else if is_query(request)? && !self.store.is_keyed_by_body() {
            // the body must be part of the cache key, and StoreInterface doesn't require it from other stores
            self.pass(request, catch)?
        } else if has_only_parsed_body(request)? {
            // PHP parsed the body, like a multipart/form-data one, and left no raw content to build the cache key from
            self.pass(request, catch)?
        } else if self.options.allow_reload && request.with(Request::is_no_cache) {
            // If allow_reload is configured and the client requests "Cache-Control: no-cache",
            // reload the cache by fetching a fresh response and caching it (if possible).
            self.record(request, "reload");
            self.fetch(request, catch)?
        } else {
            loop {
                match self.lookup(request, catch) {
                    Ok(response) => break response,
                    Err(e) if is_cache_was_locked(e.as_ref()) => {}
                    Err(e) => return Err(e),
                }
            }
        };

        if request_type == MAIN_REQUEST {
            // Expose the request actually handled by the backend (a sub-request on a cache miss)
            // to kernel.terminate listeners, as would happen behind a real reverse proxy.
            let mut state = self.state();
            state.backend_request = Some(
                state
                    .forwarded_request
                    .clone()
                    .unwrap_or_else(|| request.clone()),
            );
        }

        self.restore_response_body(request, &response)?;

        if request_type == MAIN_REQUEST {
            self.add_traces(&response)?;
            self.add_cache_status(request, &response)?;
        }

        if self.surrogate.is_some() {
            let mut state = self.state();
            if let Some(strategy) = state.surrogate_cache_strategy.as_mut() {
                if request_type == MAIN_REQUEST {
                    response.with_mut(|r| strategy.update(r))?;
                } else {
                    response.with(|r| strategy.add(r))?;
                }
            }
        }

        request
            .with_mut(|req| response.with_mut(|res| res.prepare(req).map(|_| ())))
            .map_err(foundation)?;

        if request_type == MAIN_REQUEST {
            request
                .with_mut(|req| response.with_mut(|res| res.is_not_modified(req)))
                .map_err(foundation)?;
        }

        Ok(response)
    }

    /// `terminate($request, $response)`.
    pub fn terminate_request(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        // Do not call any listeners in case of a cache hit.
        // This ensures identical behavior as if you had a separate
        // reverse caching proxy such as Varnish and the like.
        let key = Self::get_trace_key(request);
        let (fresh, backend_request) = {
            let state = self.state();
            (
                state
                    .traces
                    .iter()
                    .any(|(k, traces)| *k == key && traces.contains(&"fresh")),
                state.backend_request.clone(),
            )
        };
        if fresh {
            return Ok(());
        }

        if let Some(kernel) = self.kernel.as_terminable_kernel() {
            kernel.terminate(backend_request.as_ref().unwrap_or(request), response)?;
        }
        Ok(())
    }

    /// `HttpCache::pass()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_pass(
        &self,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.record(request, "pass");

        self.forward(request, catch, None)
    }

    /// `HttpCache::invalidate()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_invalidate(
        &self,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let response = self.pass(request, catch)?;

        // invalidate only when the response is successful
        let (successful, redirect) = response.with(|r| (r.is_successful(), r.is_redirect(None)));
        if successful || redirect {
            let attempt = || -> Result<(), Throwable> {
                self.store.invalidate(request)?;

                let server = request.with(server_with_headers);

                // As per the RFC, invalidate Location and Content-Location URLs if present and of the same origin
                for header in ["Location", "Content-Location"] {
                    let uri = response
                        .with(|r| r.headers().get(header, None))
                        .filter(|u| !u.is_empty() && u.as_bytes() != b"0");
                    if let Some(uri) = uri
                        && request
                            .with_mut(|r| is_same_origin(r, uri.as_bytes()))
                            .map_err(foundation)?
                    {
                        let sub_request = Request::create_with(
                            uri.as_bytes(),
                            Create {
                                method: Some(PhpString::from("get")),
                                server: server.clone(),
                                ..Create::default()
                            },
                        )
                        .map_err(foundation)?;

                        self.store.invalidate(&Handle::new(sub_request))?;
                    }
                }

                self.record(request, "invalidate");
                Ok(())
            };
            if let Err(e) = attempt() {
                if !instance_of(e.as_ref(), "Exception") {
                    return Err(e);
                }
                self.record(request, "invalidate-failed");

                if self.options.debug {
                    return Err(e);
                }
            }
        }

        Ok(response)
    }

    /// `HttpCache::lookup()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_lookup(
        &self,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let entry = match self.store.lookup(request) {
            Ok(entry) => entry,
            Err(e) if instance_of(e.as_ref(), "Exception") => {
                self.record(request, "lookup-failed");

                // Request throws on an invalid host or conflicting forwarded headers only once,
                // so passing the request on would hide the error from the application
                if self.options.debug || instance_of(e.as_ref(), REQUEST_EXCEPTION_INTERFACE) {
                    return Err(e);
                }

                return self.pass(request, catch);
            }
            Err(e) => return Err(e),
        };

        let Some(entry) = entry else {
            self.record(request, "miss");

            return self.fetch(request, catch);
        };

        if !self.is_fresh_enough(request, &entry)? {
            self.record(request, "stale");

            let response = self.validate(request, &entry, catch);
            // release the lock taken by is_fresh_enough(), even when nothing was stored
            self.store.unlock(request)?;

            return response;
        }

        if entry.with(|r| r.headers().has_cache_control_directive("no-cache")) {
            return self.validate(request, &entry, catch);
        }

        self.record(request, "fresh");

        entry
            .with_mut(|r| {
                let age = r.get_age()?;
                r.headers_mut().set(b"Age", age.to_string().as_str(), true)
            })
            .map_err(foundation)?;

        Ok(entry)
    }

    /// `HttpCache::validate()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_validate(
        &self,
        request: &RequestHandle,
        entry: &ResponseHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let sub_request = request.deep_clone();

        // send no head requests because we want content
        if request
            .with_mut(Request::get_method)
            .map_err(foundation)?
            .as_bytes()
            == b"HEAD"
        {
            sub_request.with_mut(|r| r.set_method("GET"));
        }

        // Send our cached validators only: a 304 for the ones of the client
        // would not tell whether the cache entry is still valid
        sub_request.with_mut(|r| {
            r.headers_mut().remove("If-Modified-Since");
            r.headers_mut().remove("If-None-Match");
        });

        // add our cached last-modified validator
        let last_modified = entry.with(|r| {
            r.headers()
                .has("Last-Modified")
                .then(|| r.headers().get("Last-Modified", None))
        });
        if let Some(last_modified) = last_modified {
            sub_request
                .with_mut(|r| {
                    r.headers_mut().set(
                        b"If-Modified-Since",
                        HeaderValues::One(last_modified),
                        true,
                    )
                })
                .map_err(foundation)?;
        }

        // add our cached etag validator
        let etag = entry
            .with(Response::get_etag)
            .filter(|e| !e.is_empty() && e.as_bytes() != b"0");
        if let Some(etag) = etag {
            sub_request
                .with_mut(|r| {
                    r.headers_mut()
                        .set(b"If-None-Match", HeaderValues::One(Some(etag)), true)
                })
                .map_err(foundation)?;
        }

        let mut response = self.forward(&sub_request, catch, Some(entry))?;

        if response.with(Response::get_status_code) == 304 {
            self.record(request, "valid");

            let new_entry = entry.deep_clone();
            new_entry.with_mut(|r| r.headers_mut().remove("Date"));

            for name in ["Date", "Expires", "Cache-Control", "ETag", "Last-Modified"] {
                let value =
                    response.with(|r| r.headers().has(name).then(|| r.headers().get(name, None)));
                if let Some(value) = value {
                    new_entry
                        .with_mut(|r| {
                            r.headers_mut()
                                .set(name.as_bytes(), HeaderValues::One(value), true)
                        })
                        .map_err(foundation)?;
                }
            }

            // the cached body can still depend on the headers that the 304 doesn't list
            let known = new_entry.with(Response::get_vary);
            let vary: Vec<PhpString> = response
                .with(Response::get_vary)
                .into_iter()
                .filter(|name| {
                    !known
                        .iter()
                        .any(|other| other.as_bytes().eq_ignore_ascii_case(name.as_bytes()))
                })
                .collect();
            if !vary.is_empty() {
                let vary: Vec<&[u8]> = vary.iter().map(PhpString::as_bytes).collect();
                let vary = PhpString::from(vary.join(b", ".as_slice()));
                new_entry
                    .with_mut(|r| r.set_vary(HeaderValues::One(Some(vary)), false).map(|_| ()))
                    .map_err(foundation)?;
            }

            response = new_entry;
        } else {
            self.record(request, "invalid");
        }

        if response.with(Response::is_cacheable).map_err(foundation)? {
            self.store(request, &response)?;
        }

        Ok(response)
    }

    /// `HttpCache::fetch()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_fetch(
        &self,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let sub_request = request.deep_clone();

        // send no head requests because we want content
        if request
            .with_mut(Request::get_method)
            .map_err(foundation)?
            .as_bytes()
            == b"HEAD"
        {
            sub_request.with_mut(|r| r.set_method("GET"));
        }

        // avoid that the backend sends no content
        sub_request.with_mut(|r| {
            r.headers_mut().remove("If-Modified-Since");
            r.headers_mut().remove("If-None-Match");
        });

        let response = self.forward(&sub_request, catch, None)?;

        if response.with(Response::is_cacheable).map_err(foundation)? {
            self.store(request, &response)?;
        }

        Ok(response)
    }

    /// `HttpCache::forward()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_forward(
        &self,
        request: &RequestHandle,
        catch: bool,
        entry: Option<&ResponseHandle>,
    ) -> Result<ResponseHandle, Throwable> {
        if let Some(hook) = self.forward_hook.get()
            && let Some(this) = self.this.upgrade()
        {
            hook(&this)?;
        }

        if let Some(surrogate) = &self.surrogate {
            surrogate.add_surrogate_capability(request)?;
        }

        // always a "master" request (as the real master request can be in cache)
        let response =
            sub_request_handler::handle(self.kernel.as_ref(), request, MAIN_REQUEST, catch)?;
        let key = Self::get_trace_key(request);
        {
            let mut state = self.state();
            state.forwarded_request = Some(request.clone());
            state
                .forwarded_statuses
                .insert(key, response.with(Response::get_status_code));
        }

        // These headers drive how the body is restored before sending the response.
        // Only the store and the surrogate may set them, never the backend.
        response.with_mut(|r| {
            r.headers_mut().remove("X-Body-File");
            r.headers_mut().remove("X-Body-Eval");
            r.headers_mut().remove("X-Content-Digest");
        });

        // Support stale-if-error given on Responses or as a config option.
        // RFC 7234 summarizes in Section 4.2.4 (but also mentions with the individual
        // Cache-Control directives) that
        //
        //      A cache MUST NOT generate a stale response if it is prohibited by an
        //      explicit in-protocol directive (e.g., by a "no-store" or "no-cache"
        //      cache directive, a "must-revalidate" cache-response-directive, or an
        //      applicable "s-maxage" or "proxy-revalidate" cache-response-directive;
        //      see Section 5.2.2).
        //
        // https://tools.ietf.org/html/rfc7234#section-4.2.4
        //
        // We deviate from this in one detail, namely that we *do* serve entries in the
        // stale-if-error case even if they have a `s-maxage` Cache-Control directive.
        if let Some(entry) = entry
            && [500, 502, 503, 504].contains(&response.with(Response::get_status_code))
            && !entry.with(|r| r.headers().has_cache_control_directive("no-cache"))
            && !entry.with(Response::must_revalidate)
        {
            let age =
                match entry.with(|r| r.headers().get_cache_control_directive("stale-if-error")) {
                    Value::Null => self.options.stale_if_error,
                    value => int_cast(&value),
                };

            // stale-if-error gives the (extra) time that the Response may be used *after* it has become stale.
            // So we compare the time the $entry has been sitting in the cache already with the
            // time it was fresh plus the allowed grace period.
            let (entry_age, max_age) = entry
                .with(|r| {
                    Ok::<_, symfony_http_foundation::exception::Error>((
                        r.get_age()?,
                        r.get_max_age()?,
                    ))
                })
                .map_err(foundation)?;
            if entry_age <= max_age.unwrap_or(0).saturating_add(age) {
                self.record(request, "stale-if-error");

                return Ok(entry.clone());
            }
        }

        // RFC 7231 Sect. 7.1.1.2 says that a server that does not have a reasonably accurate
        // clock MUST NOT send a "Date" header, although it MUST send one in most other cases
        // except for 1xx or 5xx responses where it MAY do so.
        //
        // Anyway, a client that received a message without a "Date" header MUST add it.
        if !response.with(|r| r.headers().has("Date")) {
            let now = DateTimeImmutable::from_timestamp(clock::time(), 0, TimeZone::Offset(0));
            response
                .with_mut(|r| r.set_date(&now).map(|_| ()))
                .map_err(foundation)?;
        }

        self.process_response_body(request, &response)?;

        let public = response.with(|r| r.headers().has_cache_control_directive("public"));
        if self.is_private_request(request) && !public {
            response
                .with_mut(|r| r.set_private().map(|_| ()))
                .map_err(foundation)?;
        } else if self.options.default_ttl > 0
            && response
                .with(Response::get_ttl)
                .map_err(foundation)?
                .is_none()
            && !response.with(|r| {
                r.headers()
                    .get_cache_control_directive("must-revalidate")
                    .is_truthy()
                    // marked as private, as opposed to the "private" directive that
                    // ResponseHeaderBag adds when no other directive says so
                    || r.headers().has_own_cache_control_directive("private")
            })
            && (public || {
                // A 304 freshens the stored response, so the status code of that response is the one that counts
                let status = response.with(Response::get_status_code);
                let entry = entry.filter(|_| status == 304);
                let status = entry.map_or(status, |e| e.with(Response::get_status_code));
                HEURISTICALLY_CACHEABLE.contains(&status)
            })
        {
            response
                .with_mut(|r| r.set_ttl(self.options.default_ttl).map(|_| ()))
                .map_err(foundation)?;
        }

        Ok(response)
    }

    /// `HttpCache::isFreshEnough()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_is_fresh_enough(
        &self,
        request: &RequestHandle,
        entry: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        if !entry.with(Response::is_fresh).map_err(foundation)? {
            return self.lock(request, entry);
        }

        if self.options.allow_revalidate {
            let max_age = request.with(|r| r.headers().get_cache_control_directive("max-age"));
            if !matches!(max_age, Value::Null) {
                let age = entry.with(Response::get_age).map_err(foundation)?;
                return Ok(match max_age {
                    // true > 0, and true >= any age
                    Value::Bool(true) => true,
                    value => {
                        let max_age = int_cast(&value);
                        max_age > 0 && max_age >= age
                    }
                });
            }
        }

        Ok(true)
    }

    /// `HttpCache::lock()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_lock(
        &self,
        request: &RequestHandle,
        entry: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        // try to acquire a lock to call the backend
        let lock = self.store.lock(request)?;

        if lock == Lock::Acquired {
            // we have the lock, call the backend
            return Ok(false);
        }

        // there is already another process calling the backend

        // May we serve a stale response?
        if self.may_serve_stale_while_revalidate(entry)? {
            self.record(request, "stale-while-revalidate");

            return Ok(true);
        }

        self.record(request, "waiting");

        // wait for the lock to be released
        if self.wait_for_lock(request)? {
            return Err(Arc::new(CacheWasLockedException)); // unwind back to handle(), try again
        }

        // a no-cache entry must be validated anyway, call the backend
        if entry.with(|r| r.headers().has_cache_control_directive("no-cache")) {
            return Ok(false);
        }

        // backend is slow as hell, send a 503 response (to avoid the dog pile effect)
        entry
            .with_mut(|r| {
                r.set_status_code(503, None)?;
                if !r.headers().has("X-Body-File") && !r.headers().has("X-Body-Eval") {
                    r.set_content(Some(PhpString::from("503 Service Unavailable")))?;
                }
                r.headers_mut().set(b"Retry-After", "10", true)
            })
            .map_err(foundation)?;

        Ok(true)
    }

    /// `HttpCache::store()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_store(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        let mut restore_headers: Vec<(Vec<u8>, Vec<Option<PhpString>>)> = Vec::new();
        for header in &self.options.skip_response_headers {
            let name = header.to_string_lossy().into_owned();
            let values =
                response.with(|r| r.headers().has(&name).then(|| r.headers().all_of(&name)));
            let Some(values) = values else {
                continue;
            };
            restore_headers.push((header.as_bytes().to_vec(), values));
            response.with_mut(|r| r.headers_mut().remove(&name));
        }

        let attempt = || -> Result<(), Throwable> {
            self.store.write(request, response)?;

            // A response that cannot provide its content, like StreamedResponse, is stored only if the store gave it a content digest
            let stored =
                response.with(|r| r.get_content().is_some() || r.headers().has("X-Content-Digest"));
            if stored {
                self.record(request, "store");

                response
                    .with_mut(|r| {
                        let age = r.get_age()?;
                        r.headers_mut().set(b"Age", age.to_string().as_str(), true)
                    })
                    .map_err(foundation)?;
            }
            Ok(())
        };
        let result = attempt();

        // finally
        for (header, values) in restore_headers {
            response
                .with_mut(|r| {
                    r.headers_mut()
                        .set(&header, HeaderValues::Many(values), true)
                })
                .map_err(foundation)?;
        }

        if let Err(e) = result {
            if !instance_of(e.as_ref(), "Exception") {
                return Err(e);
            }
            self.record(request, "store-failed");

            if self.options.debug {
                return Err(e);
            }
        }

        // now that the response is cached, release the lock
        self.store.unlock(request)?;
        Ok(())
    }

    /// `restoreResponseBody($request, $response)`.
    fn restore_response_body(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        const B: usize = HttpCache::BODY_EVAL_BOUNDARY_LENGTH;

        if response.with(|r| r.headers().has("X-Body-Eval")) {
            let content = response.with(|r| r.get_content().cloned().unwrap_or_default());
            let content = content.as_bytes();
            let find = |needle: &[u8], from: usize| -> Option<usize> {
                if from > content.len() || needle.is_empty() {
                    return None;
                }
                content[from..]
                    .windows(needle.len())
                    .position(|w| w == needle)
                    .map(|at| at + from)
            };
            // substr($content, $from, $length) of PHP, $length maybe negative.
            let substr = |from: usize, length: isize| -> &[u8] {
                let from = from.min(content.len());
                let rest = &content[from..];
                let end = if length < 0 {
                    rest.len().saturating_sub(length.unsigned_abs())
                } else {
                    length.unsigned_abs().min(rest.len())
                };
                &rest[..end]
            };

            let boundary = &content[..B.min(content.len())];
            let mut out = Vec::new();
            let j = find(boundary, B);
            #[expect(
                clippy::cast_possible_wrap,
                reason = "a body is shorter than isize::MAX"
            )]
            let first = j.map_or(-(B as isize), |j| (j - B) as isize);
            out.extend_from_slice(substr(B, first));
            let mut i = j.unwrap_or(0) + B;

            let surrogate = self.surrogate.clone();
            while let Some(j) = find(boundary, i) {
                let piece = &content[i..j];
                let mut parts = piece.splitn(4, |&c| c == b'\n');
                let uri = parts.next().unwrap_or_default();
                let alt = parts.next().unwrap_or_default();
                let ignore_errors = parts.next().unwrap_or_default();
                let part = parts.next().unwrap_or_default();
                i = j + B;

                let Some(surrogate) = &surrogate else {
                    return Err(PhpException::new(
                        PhpClass::Error,
                        "Call to a member function handle() on null",
                    )
                    .throwable());
                };
                let ignore_errors = !ignore_errors.is_empty() && ignore_errors != b"0";
                let included = surrogate.handle(self, uri, alt, ignore_errors)?;
                out.extend_from_slice(included.as_bytes());
                out.extend_from_slice(part);
            }

            let length = out.len();
            response
                .with_mut(|r| {
                    r.set_content(Some(PhpString::from(out)))?;
                    r.headers_mut().remove("X-Body-Eval");
                    if !r.headers().has("Transfer-Encoding") {
                        r.headers_mut().set(
                            b"Content-Length",
                            length.to_string().as_str(),
                            true,
                        )?;
                    }
                    Ok(())
                })
                .map_err(foundation)?;
        } else if response.with(|r| r.headers().has("X-Body-File")) {
            // Response does not include possibly dynamic content (ESI, SSI), so we need
            // not handle the content for HEAD requests
            if !request
                .with_mut(|r| r.is_method("HEAD"))
                .map_err(foundation)?
            {
                let file = response
                    .with(|r| r.headers().get("X-Body-File", None))
                    .unwrap_or_default();
                let body =
                    symfony_filesystem::php::file_get_contents(file.as_bytes()).unwrap_or_default();
                response
                    .with_mut(|r| r.set_content(Some(PhpString::from(body))).map(|_| ()))
                    .map_err(foundation)?;
            }
        } else {
            return Ok(());
        }

        response.with_mut(|r| r.headers_mut().remove("X-Body-File"));
        Ok(())
    }

    /// `HttpCache::processResponseBody()` itself, for an override that calls its parent.
    ///
    /// # Errors
    ///
    /// Those of the store, the surrogate and the kernel.
    pub fn parent_process_response_body(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        if let Some(surrogate) = &self.surrogate
            && surrogate.needs_parsing(response)?
        {
            surrogate.process(request, response)?;
        } else {
            response
                .with_mut(|r| {
                    let control = r.headers().get("Surrogate-Control", None);
                    if control.is_some_and(|c| c.to_string_lossy().contains("content=")) {
                        // the tags of another surrogate are only rendered for the requests that declare its capability
                        r.set_vary("Surrogate-Capability", false)?;
                    }
                    Ok(())
                })
                .map_err(foundation)?;
        }
        Ok(())
    }

    /// `isPrivateRequest($request)`: whether the Request includes
    /// authorization or other sensitive information that should cause the
    /// Response to be considered private by default.
    fn is_private_request(&self, request: &RequestHandle) -> bool {
        request.with(|r| {
            self.options.private_headers.iter().any(|key| {
                let key = String::from_utf8_lossy(key.as_bytes())
                    .replace("HTTP_", "")
                    .to_ascii_lowercase();
                if key == "cookie" {
                    !r.cookies().all().is_empty()
                } else {
                    r.headers().has(&key)
                }
            })
        })
    }

    /// `addCacheStatus($request, $response)`: reports how the main request
    /// was handled in the RFC 9211 `Cache-Status` response header.
    fn add_cache_status(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        let Some(cache) = &self.options.cache_status else {
            return Ok(());
        };

        let key = Self::get_trace_key(request);
        let traces = self
            .state()
            .traces
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_default(|(_, traces)| traces.clone());
        let has = |event: &str| traces.contains(&event);
        let status = response.with(Response::get_status_code);

        // the cache builds this response on its own when the backend stays locked, the RFC asks not to report those
        if has("waiting") && status == 503 {
            return Ok(());
        }

        let params = if has("fresh") || has("stale-while-revalidate") {
            let mut params = vec!["hit".to_owned()];
            let (max_age, age) = response
                .with(|r| {
                    Ok::<_, symfony_http_foundation::exception::Error>((
                        r.get_max_age()?,
                        r.get_age()?,
                    ))
                })
                .map_err(foundation)?;
            if let Some(max_age) = max_age {
                params.push(format!("ttl={}", max_age.saturating_sub(age)));
            }
            params
        } else {
            let (method, cacheable) = request
                .with_mut(|r| {
                    Ok::<_, symfony_http_foundation::exception::Error>((
                        r.get_method(),
                        r.is_method_cacheable()?,
                    ))
                })
                .map_err(foundation)?;
            let mut params = vec![
                if has("pass") {
                    if cacheable {
                        "fwd=bypass"
                    } else {
                        "fwd=method"
                    }
                } else if has("reload") {
                    "fwd=request"
                } else if has("valid") || has("invalid") || has("stale-if-error") {
                    "fwd=stale"
                } else if has("miss") {
                    "fwd=miss"
                } else {
                    return Ok(());
                }
                .to_owned(),
            ];

            let forwarded_key = if method.map_err(foundation)?.as_bytes() == b"HEAD" {
                // fetch() and validate() send HEAD requests to the backend as GET
                let forwarded_request = request.deep_clone();
                forwarded_request.with_mut(|r| r.set_method("GET"));
                Self::get_trace_key(&forwarded_request)
            } else {
                key
            };
            if let Some(forwarded) = self.state().forwarded_statuses.get(&forwarded_key)
                && *forwarded != status
            {
                params.push(format!("fwd-status={forwarded}"));
            }

            if has("store") {
                params.push("stored".to_owned());
            }
            params
        };

        let mut member = if is_token(cache.as_bytes()) {
            cache.as_bytes().to_vec()
        } else {
            let mut quoted = vec![b'"'];
            for &b in cache.as_bytes() {
                if matches!(b, b'"' | b'\\') {
                    quoted.push(b'\\');
                }
                quoted.push(b);
            }
            quoted.push(b'"');
            quoted
        };
        member.extend_from_slice(b"; ");
        member.extend_from_slice(params.join("; ").as_bytes());

        // the RFC asks each cache to append its own member, keeping the ones added closer to the origin
        response
            .with_mut(|r| {
                r.headers_mut()
                    .set(b"Cache-Status", PhpString::from(member), false)
            })
            .map_err(foundation)
    }

    /// `record($request, $event)`: records that an event took place.
    fn record(&self, request: &RequestHandle, event: &'static str) {
        let key = Self::get_trace_key(request);
        let mut state = self.state();
        match state.traces.iter_mut().find(|(k, _)| *k == key) {
            Some((_, traces)) => traces.push(event),
            None => state.traces.push((key, vec![event])),
        }
    }

    /// `getTraceKey($request)`: the key used in the "trace" array for a
    /// given request.
    fn get_trace_key(request: &RequestHandle) -> PhpString {
        request.with_mut(|r| {
            let mut path = r.get_path_info().unwrap_or_default().as_bytes().to_vec();
            if let Ok(Some(qs)) = r.get_query_string()
                && !qs.is_empty()
                && qs.as_bytes() != b"0"
            {
                path.push(b'?');
                path.extend_from_slice(qs.as_bytes());
            }

            let mut key = match r.get_method() {
                Ok(method) => method.as_bytes().to_vec(),
                Err(e) if e.class() == FoundationClass::SuspiciousOperation => {
                    b"_BAD_METHOD_".to_vec()
                }
                Err(_) => Vec::new(),
            };
            key.push(b' ');
            key.extend_from_slice(&path);
            PhpString::from(key)
        })
    }

    /// `mayServeStaleWhileRevalidate($entry)`: whether the given (cached)
    /// response may be served as "stale" when a revalidation is currently
    /// in progress.
    fn may_serve_stale_while_revalidate(&self, entry: &ResponseHandle) -> Result<bool, Throwable> {
        if entry.with(Response::must_revalidate) {
            return Ok(false);
        }

        let timeout = match entry.with(|r| {
            r.headers()
                .get_cache_control_directive("stale-while-revalidate")
        }) {
            Value::Null => self.options.stale_while_revalidate,
            value => int_cast(&value),
        };

        let (age, max_age) = entry
            .with(|r| {
                Ok::<_, symfony_http_foundation::exception::Error>((r.get_age()?, r.get_max_age()?))
            })
            .map_err(foundation)?;
        let ttl = max_age.unwrap_or(0) - age;

        Ok(ttl.abs() < timeout)
    }

    /// `waitForLock($request)`: waits for the store to release a locked
    /// entry.
    fn wait_for_lock(&self, request: &RequestHandle) -> Result<bool, Throwable> {
        let mut wait = 0;
        while self.store.is_locked(request)? && wait < 100 {
            usleep(50_000);
            wait += 1;
        }

        Ok(wait < 100)
    }
}

/// `$e instanceof CacheWasLockedException`, also after a method of PHP code.
fn is_cache_was_locked(e: &(dyn std::error::Error + Send + Sync + 'static)) -> bool {
    e.downcast_ref::<CacheWasLockedException>().is_some()
        || e.downcast_ref::<Thrown>()
            .is_some_and(|thrown| thrown.class == CacheWasLockedException::CLASS)
}

/// Whether the request is a `QUERY` one with parsed fields or files, but
/// no raw content.
fn has_only_parsed_body(request: &RequestHandle) -> Result<bool, Throwable> {
    request
        .with_mut(|r| {
            if r.get_method()?.as_bytes() != b"QUERY" {
                return Ok(false);
            }
            let empty = matches!(r.get_content(false)?, ContentValue::String(content) if content.is_empty());
            Ok(empty && (r.request().count() > 0 || !r.files().all().is_empty()))
        })
        .map_err(foundation)
}

/// `usleep()`: the mocked clock moves forward in `time-sensitive` tests.
fn usleep(microseconds: u64) {
    if clock::is_mocked() {
        clock::usleep(i64::try_from(microseconds).unwrap_or(i64::MAX));
    } else {
        std::thread::sleep(std::time::Duration::from_micros(microseconds));
    }
}

impl HttpKernelInterface for HttpCache {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.dispatch_handle(request, request_type, catch)
    }

    fn as_terminable_kernel(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }

    fn as_http_cache(&self) -> Option<&HttpCache> {
        Some(self)
    }
}

impl TerminableInterface for HttpCache {
    fn terminate(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        match self.methods.get() {
            Some(methods) => methods.terminate(self, request, response),
            None => self.terminate_request(request, response),
        }
    }
}

impl SurrogateCache for HttpCache {
    fn get_request(&self) -> RequestHandle {
        Self::get_request(self)
    }

    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.dispatch_handle(request, request_type, catch)
    }
}

/// The methods that a subclass can override.
impl HttpCache {
    fn dispatch_handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.handle(self, request, request_type, catch),
            None => self.handle_request(request, request_type, catch),
        }
    }

    /// `pass($request, $catch)`: forwards the Request to the backend
    /// without storing the Response in the cache.
    fn pass(&self, request: &RequestHandle, catch: bool) -> Result<ResponseHandle, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.pass(self, request, catch),
            None => self.parent_pass(request, catch),
        }
    }

    /// `invalidate($request, $catch)`: invalidates non-safe methods (like
    /// POST, PUT, and DELETE); RFC2616 13.10.
    fn invalidate(
        &self,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.invalidate(self, request, catch),
            None => self.parent_invalidate(request, catch),
        }
    }

    /// `lookup($request, $catch)`: a fresh cache entry, a validated stale
    /// one, or a response fetched on a miss.
    fn lookup(&self, request: &RequestHandle, catch: bool) -> Result<ResponseHandle, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.lookup(self, request, catch),
            None => self.parent_lookup(request, catch),
        }
    }

    /// `validate($request, $entry, $catch)`: the original request is used
    /// as a template for a conditional GET request with the backend.
    fn validate(
        &self,
        request: &RequestHandle,
        entry: &ResponseHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.validate(self, request, entry, catch),
            None => self.parent_validate(request, entry, catch),
        }
    }

    /// `fetch($request, $catch)`: unconditionally fetches a fresh response
    /// from the backend and stores it in the cache if is cacheable.
    fn fetch(&self, request: &RequestHandle, catch: bool) -> Result<ResponseHandle, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.fetch(self, request, catch),
            None => self.parent_fetch(request, catch),
        }
    }

    /// `forward($request, $catch, $entry)`: all backend requests (cache
    /// passes, fetches, cache validations) run through this method.
    fn forward(
        &self,
        request: &RequestHandle,
        catch: bool,
        entry: Option<&ResponseHandle>,
    ) -> Result<ResponseHandle, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.forward(self, request, catch, entry),
            None => self.parent_forward(request, catch, entry),
        }
    }

    /// `store($request, $response)`: writes the Response to the cache.
    fn store(&self, request: &RequestHandle, response: &ResponseHandle) -> Result<(), Throwable> {
        match self.methods.get() {
            Some(methods) => methods.store(self, request, response),
            None => self.parent_store(request, response),
        }
    }

    /// `isFreshEnough($request, $entry)`: whether the cache entry is
    /// "fresh enough" to satisfy the Request.
    fn is_fresh_enough(
        &self,
        request: &RequestHandle,
        entry: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.is_fresh_enough(self, request, entry),
            None => self.parent_is_fresh_enough(request, entry),
        }
    }

    /// `lock($request, $entry)`: locks a Request during the call to the
    /// backend; whether the cache entry can be returned even if it is
    /// stale.
    fn lock(&self, request: &RequestHandle, entry: &ResponseHandle) -> Result<bool, Throwable> {
        match self.methods.get() {
            Some(methods) => methods.lock(self, request, entry),
            None => self.parent_lock(request, entry),
        }
    }

    /// `processResponseBody($request, $response)`.
    fn process_response_body(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        match self.methods.get() {
            Some(methods) => methods.process_response_body(self, request, response),
            None => self.parent_process_response_body(request, response),
        }
    }
}

impl HttpCache {
    /// The cache as an `Arc`, as PHP's `$this`.
    pub fn this(&self) -> Option<Arc<Self>> {
        self.this.upgrade()
    }
}

/// RFC 9111, section 4.2.2: the status codes of RFC 9110, section 15.1 that
/// may get a heuristic freshness without an explicit `public`.
const HEURISTICALLY_CACHEABLE: [i64; 12] =
    [200, 203, 204, 206, 300, 301, 308, 404, 405, 410, 414, 501];

/// `'QUERY' === $request->getMethod()`.
fn is_query(request: &RequestHandle) -> Result<bool, Throwable> {
    let method = request.with_mut(Request::get_method).map_err(foundation)?;
    Ok(method.as_bytes() == b"QUERY")
}

/// `isSameOrigin($request, $uri)`: RFC 9111, section 4.4: a URI of another
/// origin than the request must not be invalidated.
fn is_same_origin(
    request: &mut Request,
    uri: &[u8],
) -> symfony_http_foundation::exception::Result<bool> {
    let Some((url, host)) = parse_url(uri).and_then(|mut url| url.host.take().map(|h| (url, h)))
    else {
        return Ok(true);
    };
    let request_scheme = request.get_scheme()?.as_bytes();
    let scheme = url
        .scheme
        .map_or_else(|| request_scheme.to_vec(), |s| s.to_ascii_lowercase());
    let port = url
        .port
        .unwrap_or(if scheme == b"https" { 443 } else { 80 });
    Ok(host.to_ascii_lowercase() == request.get_host()?.as_bytes()
        && scheme == request_scheme
        && port == int_cast(&request.get_port()?))
}

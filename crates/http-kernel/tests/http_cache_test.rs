//! HttpCacheTest.php at symfony/http-kernel v8.1.11, with its
//! `HttpCacheTestCase`, `TestHttpKernel` and `TestMultipleHttpKernel`. Names and
//! assertions are PHPUnit's.
//!
//! Adapted where PHP has something Rust has not:
//! - `@group time-sensitive`: the clock is php-value's mocked clock, so
//!   `sleep()` moves it;
//! - each test has a cache directory of its own (PHP's tests share
//!   `sys_get_temp_dir().'/http_cache'`), as Rust runs them in parallel;
//! - `TestHttpKernel` and `TestMultipleHttpKernel` are one `TestKernel`
//!   around an `HttpKernel` whose controller resolver gives a closure
//!   controller, as the PHP classes resolve to their own method;
//! - mocked stores are small `StoreInterface` structs, the anonymous
//!   `Store` subclass a struct that delegates to a `Store`; mocked
//!   dispatchers are real ones with a `kernel.terminate` listener;
//! - `assertTraceContains()`' patterns are plain words, so a substring
//!   test is the regex match;
//! - `ReflectionObject` calls of the private `Store::save()` call the
//!   public `Store::save()`;
//! - the `strict_smaxage` option is not read by upstream's `HttpCache`
//!   (`array_merge()` keeps it, nothing uses it), so it is not set;
//! - the three `pcntl_fork()` tests are `n/a` (no fork in the port).
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/HttpCacheTest.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::clock::{self, MockClock};
use php_value::datetime::{DateTimeImmutable, TimeZone};
use php_value::serialize::serialize;
use php_value::{Handle, Key, PhpArray, PhpString, Value};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::binary_file_response::{self, FileArgument};
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_kernel::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, ControllerResult,
    Parameter, ResponseHandle,
};
use symfony_http_kernel::event::TerminateEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_cache::{
    Esi, HttpCache, Lock, Options, Store, StoreInterface, TraceLevel,
};
use symfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, KernelEvents, Options as KernelOptions, TerminableInterface,
};

use crate::http_cache::CacheDir;

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;
const DATE_RFC2822: &str = "D, d M Y H:i:s O";

/// `\DateTimeImmutable::createFromFormat('U', $timestamp)->format(\DATE_RFC2822)`.
fn rfc2822(timestamp: i64) -> String {
    DateTimeImmutable::from_timestamp(timestamp, 0, TimeZone::Offset(0)).format(DATE_RFC2822)
}

/// A customizer: `function ($request, $response) { ... }`.
type Customizer = Arc<dyn Fn(&RequestHandle, &mut Response) + Send + Sync>;

/// A response a test kernel builds: `[$body, $status, $headers]`.
#[derive(Clone)]
struct Next {
    body: Option<String>,
    status: i64,
    headers: Vec<(String, String)>,
}

/// `['status' => ..., 'body' => ..., 'headers' => [...]]`.
fn next(status: i64, body: &str, headers: &[(&str, &str)]) -> Next {
    Next {
        body: Some(body.to_string()),
        status,
        headers: headers
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect(),
    }
}

enum Plan {
    /// `TestHttpKernel`.
    Single(Next, Option<Customizer>),
    /// `TestMultipleHttpKernel`: `array_shift()` of each list.
    Multiple(VecDeque<Next>),
    /// A subclass whose `callController()` builds its own response.
    Custom(Arc<dyn Fn(&RequestHandle) -> Response + Send + Sync>),
}

/// The state `TestHttpKernel` keeps in its properties.
struct KernelState {
    plan: Mutex<Plan>,
    called: AtomicBool,
    catch: AtomicBool,
    /// `[$trustedProxies, $trustedHeaderSet, $request]` of the last
    /// `handle()`.
    backend_request: Mutex<Option<(Vec<PhpString>, i64, RequestHandle)>>,
}

impl KernelState {
    /// `callController($request)`.
    fn call_controller(&self, request: &RequestHandle) -> ResponseHandle {
        self.called.store(true, Ordering::SeqCst);
        let (next, customizer) = match &mut *self.plan.lock().unwrap() {
            Plan::Single(next, customizer) => (next.clone(), customizer.clone()),
            Plan::Multiple(list) => (
                list.pop_front()
                    .expect("TestMultipleHttpKernel has no response left"),
                None,
            ),
            Plan::Custom(build) => return Handle::new(build(request)),
        };
        let headers = ResponseHeaderBag::new(
            next.headers
                .iter()
                .map(|(k, v)| (k.as_str(), HeaderValues::from(v.as_str()))),
        )
        .unwrap();
        let mut response = Response::new(next.body.as_deref(), next.status, headers).unwrap();
        if let Some(customizer) = customizer {
            customizer(request, &mut response);
        }
        Handle::new(response)
    }
}

/// `getController()`: `$this->callController(...)`.
struct Resolver(Arc<KernelState>);

impl ControllerResolverInterface for Resolver {
    fn get_controller(&self, request: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        let state = self.0.clone();
        let request = request.clone();
        Ok(Some(Controller::new(move |_| {
            Ok(ControllerResult::Response(state.call_controller(&request)))
        })))
    }
}

/// `getArguments()`: `[$request]`, which the closure already holds.
struct Arguments;

impl ArgumentResolverInterface for Arguments {
    fn get_arguments(
        &self,
        request: &RequestHandle,
        _controller: &Controller,
        _reflector: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        Ok(vec![symfony_http_kernel::controller::request_value(
            request,
        )])
    }
}

/// `TestHttpKernel` / `TestMultipleHttpKernel`: an `HttpKernel` that is
/// its own controller and argument resolver.
struct TestKernel {
    http: Arc<HttpKernel>,
    state: Arc<KernelState>,
}

impl TestKernel {
    fn new(plan: Plan, dispatcher: Option<Arc<EventDispatcher>>) -> Arc<Self> {
        let state = Arc::new(KernelState {
            plan: Mutex::new(plan),
            called: AtomicBool::new(false),
            catch: AtomicBool::new(false),
            backend_request: Mutex::new(None),
        });
        let http = HttpKernel::new(
            dispatcher.unwrap_or_else(|| Arc::new(EventDispatcher::new())),
            Arc::new(Resolver(state.clone())),
            KernelOptions {
                request_stack: None,
                argument_resolver: Arc::new(Arguments),
                handle_all_throwables: true,
            },
        );
        Arc::new(Self { http, state })
    }

    /// `assert($callback)`: the callback sees the backend request with the
    /// trusted proxies the kernel saw.
    fn assert(&self, callback: impl FnOnce(&RequestHandle)) {
        let trusted_config = (
            Request::get_trusted_proxies(),
            Request::get_trusted_header_set(),
        );
        let (proxies, header_set, backend_request) =
            self.state.backend_request.lock().unwrap().clone().unwrap();
        Request::set_trusted_proxies(proxies, header_set).unwrap();
        callback(&backend_request);
        Request::set_trusted_proxies(trusted_config.0, trusted_config.1).unwrap();
    }

    fn has_been_called(&self) -> bool {
        self.state.called.load(Ordering::SeqCst)
    }

    fn is_catching_exceptions(&self) -> bool {
        self.state.catch.load(Ordering::SeqCst)
    }

    fn reset(&self) {
        self.state.called.store(false, Ordering::SeqCst);
    }
}

impl HttpKernelInterface for TestKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.state.catch.store(catch, Ordering::SeqCst);
        *self.state.backend_request.lock().unwrap() = Some((
            Request::get_trusted_proxies(),
            Request::get_trusted_header_set(),
            request.clone(),
        ));
        self.http.handle(request, request_type, catch)
    }

    fn as_terminable_kernel(&self) -> Option<&dyn TerminableInterface> {
        self.http.as_terminable_kernel()
    }
}

/// `HttpCacheTestCase`'s properties.
struct Test {
    dir: CacheDir,
    kernel: Option<Arc<TestKernel>>,
    cache: Option<Arc<HttpCache>>,
    /// `$this->cacheConfig`; `debug` is `None` until `request()` sets it.
    cache_config: Options,
    debug: Option<bool>,
    request: Option<RequestHandle>,
    response: Option<ResponseHandle>,
    responses: Vec<ResponseHandle>,
    catch: bool,
    store: Option<Arc<dyn StoreInterface>>,
    _clock: MockClock,
}

impl Drop for Test {
    fn drop(&mut self) {
        // tearDown(): $this->cache?->getStore()->cleanup();
        if let Some(cache) = &self.cache {
            let _ = cache.get_store().cleanup();
        }
    }
}

fn test() -> Test {
    Request::set_trusted_proxies(Vec::<PhpString>::new(), -1).unwrap();
    Test {
        dir: CacheDir::new(),
        kernel: None,
        cache: None,
        cache_config: Options::default(),
        debug: None,
        request: None,
        response: None,
        responses: Vec::new(),
        catch: false,
        store: None,
        _clock: clock::mock(1_700_000_000),
    }
}

/// The server, cookie and header arrays of `request()`.
type Pairs<'a> = &'a [(&'a str, &'a str)];

fn array(pairs: Pairs<'_>) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(*k, Value::string(*v));
    }
    array
}

/// `Request::create($uri, $method, [], [], [], [], $content)`.
fn create_query(uri: &str, method: &str, content: &str) -> RequestHandle {
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from(method)),
                content: Content::from(content),
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

impl Test {
    fn create_store(&self) -> Arc<Store> {
        Arc::new(Store::new(self.dir.path(), None).unwrap())
    }

    fn kernel(&self) -> &Arc<TestKernel> {
        self.kernel.as_ref().unwrap()
    }

    fn cache(&self) -> &Arc<HttpCache> {
        self.cache.as_ref().unwrap()
    }

    fn response(&self) -> &ResponseHandle {
        self.response.as_ref().unwrap()
    }

    fn assert_http_kernel_is_called(&self) {
        assert!(self.kernel().has_been_called());
    }

    fn assert_http_kernel_is_not_called(&self) {
        assert!(!self.kernel().has_been_called());
    }

    fn assert_response_ok(&self) {
        assert_eq!(200, self.status());
    }

    /// `implode(', ', current($this->cache->getTraces()))`.
    fn trace(&self) -> String {
        let traces = self.cache().get_traces();
        traces
            .first()
            .map_or_else(String::new, |(_, events)| events.join(", "))
    }

    fn assert_trace_contains(&self, trace: &str) {
        let traces = self.trace();
        assert!(
            traces.contains(trace),
            "{traces:?} does not match /{trace}/"
        );
    }

    fn assert_trace_not_contains(&self, trace: &str) {
        let traces = self.trace();
        assert!(!traces.contains(trace), "{traces:?} matches /{trace}/");
    }

    /// `getTraces()[$key]`.
    fn traces_of(&self, key: &str) -> Vec<&'static str> {
        self.cache()
            .get_traces()
            .into_iter()
            .find(|(k, _)| k.as_bytes() == key.as_bytes())
            .map(|(_, events)| events)
            .unwrap()
    }

    fn assert_exceptions_are_caught(&self) {
        assert!(self.kernel().is_catching_exceptions());
    }

    fn assert_exceptions_are_not_caught(&self) {
        assert!(!self.kernel().is_catching_exceptions());
    }

    /// `request($method, $uri, $server, $cookies, $esi, $headers)`.
    fn request_with(
        &mut self,
        method: &str,
        uri: &str,
        server: Pairs<'_>,
        cookies: Pairs<'_>,
        esi: bool,
        headers: Pairs<'_>,
    ) {
        self.try_request_with(method, uri, server, cookies, esi, headers)
            .unwrap();
    }

    /// `request()`, with what `handle()` throws.
    fn try_request_with(
        &mut self,
        method: &str,
        uri: &str,
        server: Pairs<'_>,
        cookies: Pairs<'_>,
        esi: bool,
        headers: Pairs<'_>,
    ) -> Result<(), Throwable> {
        let kernel = self
            .kernel
            .clone()
            .expect("You must call setNextResponse() before calling request().");
        kernel.reset();

        if self.store.is_none() {
            self.store = Some(self.create_store());
        }
        if self.debug.is_none() {
            self.debug = Some(true);
        }

        let esi: Option<Arc<dyn symfony_http_kernel::http_cache::SurrogateInterface>> =
            esi.then(|| Arc::new(Esi::new()) as _);
        let mut options = self.cache_config.clone();
        options.debug = self.debug.unwrap_or(false);
        let cache = HttpCache::new(kernel, self.store.clone().unwrap(), esi, options);
        let request = Handle::new(
            Request::create_with(
                uri,
                Create {
                    method: Some(PhpString::from(method)),
                    cookies: array(cookies),
                    server: array(server),
                    ..Create::default()
                },
            )
            .unwrap(),
        );
        request
            .with_mut(|r| {
                r.headers_mut()
                    .add(headers.iter().map(|(k, v)| (*k, HeaderValues::from(*v))))
            })
            .unwrap();
        self.cache = Some(cache.clone());
        self.request = Some(request.clone());
        let response = cache.handle_request(&request, MAIN_REQUEST, self.catch)?;
        self.responses.push(response.clone());
        self.response = Some(response);
        Ok(())
    }

    fn request(&mut self, method: &str, uri: &str) {
        self.request_with(method, uri, &[], &[], false, &[]);
    }

    fn request_server(&mut self, method: &str, uri: &str, server: Pairs<'_>) {
        self.request_with(method, uri, server, &[], false, &[]);
    }

    fn request_esi(&mut self, method: &str, uri: &str) {
        self.request_with(method, uri, &[], &[], true, &[]);
    }

    /// `getMetaStorageValues()`.
    fn get_meta_storage_values(&self) -> Vec<Vec<u8>> {
        fn walk(dir: &std::path::Path, values: &mut Vec<Vec<u8>>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, values);
                } else {
                    values.push(std::fs::read(&path).unwrap());
                }
            }
        }
        let mut values = Vec::new();
        walk(&self.dir.0.join("md"), &mut values);
        values
    }

    /// `setNextResponse($statusCode, $headers, $body, $customizer,
    /// $eventDispatcher)`.
    fn set_next_response_with(
        &mut self,
        status: i64,
        headers: Pairs<'_>,
        body: &str,
        customizer: Option<Customizer>,
        dispatcher: Option<Arc<EventDispatcher>>,
    ) {
        self.kernel = Some(TestKernel::new(
            Plan::Single(next(status, body, headers), customizer),
            dispatcher,
        ));
    }

    fn set_next_response(&mut self, status: i64, headers: Pairs<'_>, body: &str) {
        self.set_next_response_with(status, headers, body, None, None);
    }

    /// `setNextResponse()`: a 200 "Hello World".
    fn set_default_response(&mut self) {
        self.set_next_response(200, &[], "Hello World");
    }

    fn customize(
        &mut self,
        status: i64,
        headers: Pairs<'_>,
        body: &str,
        customizer: impl Fn(&RequestHandle, &mut Response) + Send + Sync + 'static,
    ) {
        self.set_next_response_with(status, headers, body, Some(Arc::new(customizer)), None);
    }

    fn set_next_responses(&mut self, responses: Vec<Next>) {
        self.kernel = Some(TestKernel::new(Plan::Multiple(responses.into()), None));
    }

    fn catch_exceptions(&mut self, catch: bool) {
        self.catch = catch;
    }

    fn status(&self) -> i64 {
        self.response().with(Response::get_status_code)
    }

    fn content(&self) -> String {
        self.response().with(|r| {
            r.get_content()
                .map_or_else(String::new, |c| c.to_string_lossy().into_owned())
        })
    }

    fn header(&self, name: &str) -> Option<String> {
        self.response().with(|r| {
            r.headers()
                .get(name, None)
                .map(|v| v.to_string_lossy().into_owned())
        })
    }

    fn has_header(&self, name: &str) -> bool {
        self.response().with(|r| r.headers().has(name))
    }

    /// `$response->headers->get('Age')` as `assertEquals()` compares it
    /// with an int.
    fn age_header(&self) -> i64 {
        self.header("Age").unwrap().parse().unwrap()
    }

    fn ttl(&self) -> Option<i64> {
        self.response().with(|r| r.get_ttl().unwrap())
    }

    /// Expire the stored entry: `$tmp = unserialize($values[0])`, then
    /// `$tmp[0][1][$header] = $value` saved back by `Store::save()` under
    /// `'md'.hash('sha256', 'http://localhost/')`.
    fn rewrite_stored_header(&self, header: &str, value: &str) {
        let values = self.get_meta_storage_values();
        assert_eq!(1, values.len());
        let store = self.create_store();
        let key = store
            .get_cache_key(&crate::http_cache::create("http://localhost/"))
            .unwrap();
        let mut tmp = store.get_metadata(key.as_bytes());
        let Some(Value::Array(entry)) = tmp.get_mut(&Key::from(0_i64)) else {
            panic!("no entry")
        };
        let Some(Value::Array(headers)) = entry.get_mut(&Key::from(1_i64)) else {
            panic!("no response headers")
        };
        headers.insert(header, Value::string(value));
        assert!(store.save(
            key.as_bytes(),
            serialize(&Value::Array(tmp)).as_bytes(),
            true
        ));
    }
}

/// `TestKernel` at the end of HttpCacheTest.php: not terminable.
struct NonTerminableKernel {
    terminate_called: AtomicBool,
}

impl HttpKernelInterface for NonTerminableKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        unreachable!("never handled")
    }
}

/// The mocked `Kernel`: terminable, `terminate()` counted.
struct TerminableKernel {
    terminate_calls: AtomicUsize,
}

impl HttpKernelInterface for TerminableKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        unreachable!("never handled")
    }

    fn as_terminable_kernel(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
}

impl TerminableInterface for TerminableKernel {
    fn terminate(
        &self,
        _request: &RequestHandle,
        _response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        self.terminate_calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `$this->createStub(StoreInterface::class)` (or of `Store`): each
/// method returns its type's default value, `lookup()` and `lock()`
/// answer as configured.
/// The `with()` callback of a mocked `write()`.
type WriteCheck = Box<dyn Fn(&RequestHandle, &ResponseHandle) + Send + Sync>;

#[derive(Default)]
struct StubStore {
    lookup: Option<Arc<Store>>,
    /// `willReturnOnConsecutiveCalls(...)` of `lock()`.
    locks: Mutex<VecDeque<Lock>>,
    /// `write()`'s expectation, with its call count.
    write: Option<WriteCheck>,
    writes: AtomicUsize,
}

impl StoreInterface for StubStore {
    fn lookup(&self, request: &RequestHandle) -> Result<Option<ResponseHandle>, Throwable> {
        match &self.lookup {
            Some(store) => store.lookup(request),
            None => Ok(None),
        }
    }

    fn write(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<PhpString, Throwable> {
        self.writes.fetch_add(1, Ordering::SeqCst);
        if let Some(write) = &self.write {
            write(request, response);
        }
        Ok(PhpString::from(""))
    }

    fn invalidate(&self, _request: &RequestHandle) -> Result<(), Throwable> {
        Ok(())
    }

    fn lock(&self, _request: &RequestHandle) -> Result<Lock, Throwable> {
        Ok(self
            .locks
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Lock::Refused))
    }

    fn unlock(&self, _request: &RequestHandle) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn is_locked(&self, _request: &RequestHandle) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn purge(&self, _url: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn cleanup(&self) -> Result<(), Throwable> {
        Ok(())
    }
}

#[test]
fn testTerminateDelegatesTerminationOnlyForTerminableInterface() {
    let store_mock: Arc<dyn StoreInterface> = Arc::new(StubStore::default());

    // does not implement TerminableInterface
    let kernel = Arc::new(NonTerminableKernel {
        terminate_called: AtomicBool::new(false),
    });
    let http_cache = HttpCache::new(kernel.clone(), store_mock.clone(), None, Options::default());
    http_cache
        .terminate_request(
            &crate::http_cache::create("/"),
            &crate::http_cache::new_response("", 200, &[]),
        )
        .unwrap();

    assert!(
        !kernel.terminate_called.load(Ordering::SeqCst),
        "terminate() is never called if the kernel class does not implement TerminableInterface"
    );

    // implements TerminableInterface
    let kernel_mock = Arc::new(TerminableKernel {
        terminate_calls: AtomicUsize::new(0),
    });
    let kernel = HttpCache::new(kernel_mock.clone(), store_mock, None, Options::default());
    kernel
        .terminate_request(
            &crate::http_cache::create("/"),
            &crate::http_cache::new_response("", 200, &[]),
        )
        .unwrap();
    assert_eq!(1, kernel_mock.terminate_calls.load(Ordering::SeqCst));
}

/// A dispatcher that records the requests of its `kernel.terminate`
/// events.
fn terminate_recorder() -> (Arc<EventDispatcher>, Arc<Mutex<Vec<RequestHandle>>>) {
    let dispatcher = Arc::new(EventDispatcher::new());
    let terminate_events: Arc<Mutex<Vec<RequestHandle>>> = Arc::default();
    let sink = terminate_events.clone();
    dispatcher
        .add_listener(
            KernelEvents::TERMINATE,
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_mut::<TerminateEvent>()
                    .ok_or("unexpected event type")?;
                sink.lock().unwrap().push(event.get_request().clone());
                Ok(())
            }),
            0,
        )
        .unwrap();
    (dispatcher, terminate_events)
}

#[test]
fn testDoesNotCallTerminateOnFreshResponse() {
    let mut t = test();
    let (event_dispatcher, terminate_events) = terminate_recorder();

    t.set_next_response_with(
        200,
        &[("ETag", "1234"), ("Cache-Control", "public, s-maxage=60")],
        "Hello World",
        None,
        Some(event_dispatcher),
    );

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    t.cache()
        .terminate_request(t.request.as_ref().unwrap(), t.response())
        .unwrap();

    clock::sleep(2);

    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("fresh");
    assert_eq!(2, t.age_header());
    t.cache()
        .terminate_request(t.request.as_ref().unwrap(), t.response())
        .unwrap();

    assert_eq!(1, terminate_events.lock().unwrap().len());
}

#[rstest]
#[case::get_is_forwarded_as_is("GET", "GET")]
// HEAD requests are forwarded to the backend as GET sub-requests
#[case::head_is_forwarded_as_get("HEAD", "GET")]
fn testTerminateUsesBackendRequestOnCacheMiss(#[case] method: &str, #[case] expected_method: &str) {
    let mut t = test();
    let (event_dispatcher, terminate_events) = terminate_recorder();

    t.set_next_response_with(
        200,
        &[("Cache-Control", "public, s-maxage=60")],
        "Hello World",
        Some(Arc::new(|request: &RequestHandle, _: &mut Response| {
            request.with_mut(|r| {
                r.attributes_mut()
                    .set("terminate_attribute", Value::string("present"));
            });
        })),
        Some(event_dispatcher),
    );

    t.request(method, "/");
    t.cache()
        .terminate_request(t.request.as_ref().unwrap(), t.response())
        .unwrap();

    let terminate_events = terminate_events.lock().unwrap();
    assert_eq!(1, terminate_events.len());
    assert_eq!(
        expected_method.as_bytes(),
        terminate_events[0]
            .with_mut(|r| r.get_method().unwrap())
            .as_bytes()
    );
    assert_eq!(
        Value::string("present"),
        terminate_events[0].with(|r| r.attributes().get("terminate_attribute", Value::Null))
    );
}

#[test]
fn testPassesOnNonGetHeadRequests() {
    let mut t = test();
    t.set_next_response(200, &[], "Hello World");
    t.request("POST", "/");
    t.assert_http_kernel_is_called();
    t.assert_response_ok();
    t.assert_trace_contains("pass");
    assert!(!t.has_header("Age"));
}

#[test]
fn testPassesSuspiciousMethodRequests() {
    let mut t = test();
    t.set_next_response(200, &[], "Hello World");
    t.request_server(
        "POST",
        "/",
        &[("HTTP_X-HTTP-Method-Override", "__CONSTRUCT")],
    );
    t.assert_http_kernel_is_called();
    t.assert_response_ok();
    t.assert_trace_not_contains("stale");
    t.assert_trace_not_contains("invalid");
    assert!(!t.has_header("Age"));
}

#[test]
fn testInvalidatesOnPostPutDeleteRequests() {
    let mut t = test();
    for method in ["post", "put", "delete"] {
        t.set_next_response(200, &[], "Hello World");
        t.request(method, "/");

        t.assert_http_kernel_is_called();
        t.assert_response_ok();
        t.assert_trace_contains("invalidate");
        t.assert_trace_contains("pass");
    }
}

#[test]
fn testDoesNotCacheWithAuthorizationRequestHeaderAndNonPublicResponse() {
    let mut t = test();
    t.set_next_response(200, &[("ETag", "\"Foo\"")], "Hello World");
    t.request_server("GET", "/", &[("HTTP_AUTHORIZATION", "basic foobarbaz")]);

    t.assert_http_kernel_is_called();
    t.assert_response_ok();
    assert_eq!(Some("private"), t.header("Cache-Control").as_deref());

    t.assert_trace_contains("miss");
    t.assert_trace_not_contains("store");
    assert!(!t.has_header("Age"));
}

#[test]
fn testDoesCacheWithAuthorizationRequestHeaderAndPublicResponse() {
    let mut t = test();
    t.set_next_response(
        200,
        &[("Cache-Control", "public"), ("ETag", "\"Foo\"")],
        "Hello World",
    );
    t.request_server("GET", "/", &[("HTTP_AUTHORIZATION", "basic foobarbaz")]);

    t.assert_http_kernel_is_called();
    t.assert_response_ok();
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    assert!(t.has_header("Age"));
    assert_eq!(Some("public"), t.header("Cache-Control").as_deref());
}

#[test]
fn testDoesNotCacheWithCookieHeaderAndNonPublicResponse() {
    let mut t = test();
    t.set_next_response(200, &[("ETag", "\"Foo\"")], "Hello World");
    t.request_with("GET", "/", &[], &[("foo", "bar")], false, &[]);

    t.assert_http_kernel_is_called();
    t.assert_response_ok();
    assert_eq!(Some("private"), t.header("Cache-Control").as_deref());
    t.assert_trace_contains("miss");
    t.assert_trace_not_contains("store");
    assert!(!t.has_header("Age"));
}

#[test]
fn testDoesNotCacheRequestsWithACookieHeader() {
    let mut t = test();
    t.set_next_response(200, &[], "Hello World");
    t.request_with("GET", "/", &[], &[("foo", "bar")], false, &[]);

    t.assert_http_kernel_is_called();
    t.assert_response_ok();
    assert_eq!(Some("private"), t.header("Cache-Control").as_deref());
    t.assert_trace_contains("miss");
    t.assert_trace_not_contains("store");
    assert!(!t.has_header("Age"));
}

#[test]
fn testRespondsWith304WhenIfModifiedSinceMatchesLastModified() {
    let mut t = test();
    let time = rfc2822(clock::time());

    t.set_next_response(
        200,
        &[
            ("Cache-Control", "public"),
            ("Last-Modified", &time),
            ("Content-Type", "text/plain"),
        ],
        "Hello World",
    );
    t.request_server("GET", "/", &[("HTTP_IF_MODIFIED_SINCE", &time)]);

    t.assert_http_kernel_is_called();
    assert_eq!(304, t.status());
    // assertEquals('', null)
    assert_eq!("", t.header("Content-Type").unwrap_or_default());
    assert_eq!("", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
}

#[test]
fn testRespondsWith304WhenIfNoneMatchMatchesETag() {
    let mut t = test();
    t.set_next_response(
        200,
        &[
            ("Cache-Control", "public"),
            ("ETag", "12345"),
            ("Content-Type", "text/plain"),
        ],
        "Hello World",
    );
    t.request_server("GET", "/", &[("HTTP_IF_NONE_MATCH", "12345")]);

    t.assert_http_kernel_is_called();
    assert_eq!(304, t.status());
    assert_eq!("", t.header("Content-Type").unwrap_or_default());
    assert!(t.has_header("ETag"));
    assert_eq!("", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
}

#[test]
fn testRespondsWith304WhenIfNoneMatchAndIfModifiedSinceBothMatch() {
    let mut t = test();
    let time = rfc2822(clock::time());

    let last_modified = time.clone();
    t.customize(200, &[], "", move |_, response| {
        response.set_status_code(200, None).unwrap();
        let headers = response.headers_mut();
        headers.set(b"ETag", "12345", true).unwrap();
        headers
            .set(b"Last-Modified", last_modified.as_str(), true)
            .unwrap();
        headers.set(b"Content-Type", "text/plain", true).unwrap();
        response
            .set_content(Some(PhpString::from("Hello World")))
            .unwrap();
    });

    // only ETag matches
    let t_3600 = rfc2822(clock::time() - 3600);
    t.request_server(
        "GET",
        "/",
        &[
            ("HTTP_IF_NONE_MATCH", "12345"),
            ("HTTP_IF_MODIFIED_SINCE", &t_3600),
        ],
    );
    t.assert_http_kernel_is_called();
    assert_eq!(304, t.status());

    // only Last-Modified matches
    t.request_server(
        "GET",
        "/",
        &[
            ("HTTP_IF_NONE_MATCH", "1234"),
            ("HTTP_IF_MODIFIED_SINCE", &time),
        ],
    );
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());

    // Both matches
    t.request_server(
        "GET",
        "/",
        &[
            ("HTTP_IF_NONE_MATCH", "12345"),
            ("HTTP_IF_MODIFIED_SINCE", &time),
        ],
    );
    t.assert_http_kernel_is_called();
    assert_eq!(304, t.status());
}

#[test]
fn testIncrementsMaxAgeWhenNoDateIsSpecifiedEventWhenUsingETag() {
    let mut t = test();
    t.set_next_response(
        200,
        &[("ETag", "1234"), ("Cache-Control", "public, s-maxage=60")],
        "Hello World",
    );

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");

    clock::sleep(2);

    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("fresh");
    assert_eq!(2, t.age_header());
}

#[test]
fn testValidatesPrivateResponsesCachedOnTheClient() {
    let mut t = test();
    t.customize(200, &[], "", |request, response| {
        // preg_split('/\s*,\s*/', $request->headers->get('IF_NONE_MATCH', ''))
        let (etags, authenticated) = request.with(|r| {
            let header = r
                .headers()
                .get("IF_NONE_MATCH", Some(""))
                .unwrap_or_default();
            let etags: Vec<String> = header
                .to_string_lossy()
                .split(',')
                .map(|s| s.trim().to_string())
                .collect();
            (etags, r.cookies().has("authenticated"))
        });
        let (cache_control, tag, data) = if authenticated {
            ("private, no-store", "\"private tag\"", "private data")
        } else {
            ("public", "\"public tag\"", "public data")
        };
        response
            .headers_mut()
            .set(b"Cache-Control", cache_control, true)
            .unwrap();
        response.set_etag(Some(tag.as_bytes()), false).unwrap();
        if etags.iter().any(|e| e == tag) {
            response.set_status_code(304, None).unwrap();
        } else {
            response.set_status_code(200, None).unwrap();
            response
                .headers_mut()
                .set(b"Content-Type", "text/plain", true)
                .unwrap();
            response.set_content(Some(PhpString::from(data))).unwrap();
        }
    });

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert_eq!(Some("\"public tag\""), t.header("ETag").as_deref());
    assert_eq!("public data", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");

    t.request_with("GET", "/", &[], &[("authenticated", "")], false, &[]);
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert_eq!(Some("\"private tag\""), t.header("ETag").as_deref());
    assert_eq!("private data", t.content());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("invalid");
    t.assert_trace_not_contains("store");
}

#[test]
fn testStoresResponsesWhenNoCacheRequestDirectivePresent() {
    let mut t = test();
    let time = rfc2822(clock::time() + 5);

    t.set_next_response(
        200,
        &[("Cache-Control", "public"), ("Expires", &time)],
        "Hello World",
    );
    t.request_server("GET", "/", &[("HTTP_CACHE_CONTROL", "no-cache")]);

    t.assert_http_kernel_is_called();
    t.assert_trace_contains("store");
    assert!(t.has_header("Age"));
}

/// `++$count; $response->setContent(1 == $count ? 'Hello World' :
/// 'Goodbye World')`.
fn hello_then_goodbye(count: &Arc<AtomicUsize>) -> impl Fn(&RequestHandle, &mut Response) + use<> {
    let count = count.clone();
    move |_, response| {
        let count = count.fetch_add(1, Ordering::SeqCst) + 1;
        let content = if count == 1 {
            "Hello World"
        } else {
            "Goodbye World"
        };
        response
            .set_content(Some(PhpString::from(content)))
            .unwrap();
    }
}

#[test]
fn testReloadsResponsesWhenCacheHitsButNoCacheRequestDirectivePresentWhenAllowReloadIsSetTrue() {
    let mut t = test();
    let count = Arc::new(AtomicUsize::new(0));
    t.customize(
        200,
        &[("Cache-Control", "public, max-age=10000")],
        "",
        hello_then_goodbye(&count),
    );

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("store");

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("fresh");

    t.cache_config.allow_reload = true;
    t.request_server("GET", "/", &[("HTTP_CACHE_CONTROL", "no-cache")]);
    assert_eq!(200, t.status());
    assert_eq!("Goodbye World", t.content());
    t.assert_trace_contains("reload");
    t.assert_trace_contains("store");
}

#[test]
fn testDoesNotReloadResponsesWhenAllowReloadIsSetFalseDefault() {
    let mut t = test();
    let count = Arc::new(AtomicUsize::new(0));
    t.customize(
        200,
        &[("Cache-Control", "public, max-age=10000")],
        "",
        hello_then_goodbye(&count),
    );

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("store");

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("fresh");

    t.cache_config.allow_reload = false;
    t.request_server("GET", "/", &[("HTTP_CACHE_CONTROL", "no-cache")]);
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_not_contains("reload");

    t.request_server("GET", "/", &[("HTTP_CACHE_CONTROL", "no-cache")]);
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_not_contains("reload");
}

/// `++$count; Cache-Control: public, max-age=10000; setETag($count);`
/// then Hello or Goodbye.
fn etag_count(count: &Arc<AtomicUsize>) -> impl Fn(&RequestHandle, &mut Response) + use<> {
    let count = count.clone();
    move |_, response| {
        let count = count.fetch_add(1, Ordering::SeqCst) + 1;
        response
            .headers_mut()
            .set(b"Cache-Control", "public, max-age=10000", true)
            .unwrap();
        response
            .set_etag(Some(count.to_string().as_bytes()), false)
            .unwrap();
        let content = if count == 1 {
            "Hello World"
        } else {
            "Goodbye World"
        };
        response
            .set_content(Some(PhpString::from(content)))
            .unwrap();
    }
}

#[test]
fn testRevalidatesFreshCacheEntryWhenMaxAgeRequestDirectiveIsExceededWhenAllowRevalidateOptionIsSetTrue()
 {
    let mut t = test();
    let count = Arc::new(AtomicUsize::new(0));
    t.customize(200, &[], "", etag_count(&count));

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("store");

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("fresh");

    t.cache_config.allow_revalidate = true;
    t.request_server("GET", "/", &[("HTTP_CACHE_CONTROL", "max-age=0")]);
    assert_eq!(200, t.status());
    assert_eq!("Goodbye World", t.content());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("invalid");
    t.assert_trace_contains("store");
}

#[test]
fn testDoesNotRevalidateFreshCacheEntryWhenEnableRevalidateOptionIsSetFalseDefault() {
    let mut t = test();
    let count = Arc::new(AtomicUsize::new(0));
    t.customize(200, &[], "", etag_count(&count));

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("store");

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("fresh");

    t.cache_config.allow_revalidate = false;
    t.request_server("GET", "/", &[("HTTP_CACHE_CONTROL", "max-age=0")]);
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_not_contains("stale");
    t.assert_trace_not_contains("invalid");
    t.assert_trace_contains("fresh");

    t.request_server("GET", "/", &[("HTTP_CACHE_CONTROL", "max-age=0")]);
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_not_contains("stale");
    t.assert_trace_not_contains("invalid");
    t.assert_trace_contains("fresh");
}

#[test]
fn testFetchesResponseFromBackendWhenCacheMisses() {
    let mut t = test();
    let time = rfc2822(clock::time() + 5);
    t.set_next_response(
        200,
        &[("Cache-Control", "public"), ("Expires", &time)],
        "Hello World",
    );

    t.request("GET", "/");
    assert_eq!(200, t.status());
    t.assert_trace_contains("miss");
    assert!(t.has_header("Age"));
}

#[test]
fn testDoesNotCacheSomeStatusCodeResponses() {
    let mut t = test();
    let codes = (201..=202)
        .chain(204..=206)
        .chain(303..=305)
        .chain(400..=403)
        .chain(405..=409)
        .chain(411..=417)
        .chain(500..=505);
    for code in codes {
        let time = rfc2822(clock::time() + 5);
        t.set_next_response(code, &[("Expires", &time)], "Hello World");

        t.request("GET", "/");
        assert_eq!(code, t.status());
        t.assert_trace_not_contains("store");
        assert!(!t.has_header("Age"));
    }
}

#[test]
fn testDoesNotCacheResponsesWithExplicitNoStoreDirective() {
    let mut t = test();
    let time = rfc2822(clock::time() + 5);
    t.set_next_response(
        200,
        &[("Expires", &time), ("Cache-Control", "no-store")],
        "Hello World",
    );

    t.request("GET", "/");
    t.assert_trace_not_contains("store");
    assert!(!t.has_header("Age"));
}

#[test]
fn testDoesNotCacheResponsesWithoutFreshnessInformationOrAValidator() {
    let mut t = test();
    t.set_default_response();

    t.request("GET", "/");
    assert_eq!(200, t.status());
    t.assert_trace_not_contains("store");
}

/// The echoed output of `$response->sendContent()`.
fn send_content(response: &ResponseHandle) -> Vec<u8> {
    use symfony_http_foundation::php::{OutputCall, with_output};
    with_output(|o| o.calls.clear());
    response.with_mut(|r| r.send_content().map(|_| ())).unwrap();
    with_output(|o| {
        o.calls
            .drain(..)
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.as_bytes().to_vec()),
                _ => None,
            })
            .flatten()
            .collect()
    })
}

#[test]
fn testDoesNotCacheBinaryFileResponses() {
    let mut t = test();
    let file = t.dir.0.with_extension("sf_binary_file");
    std::fs::write(&file, "Hello World").unwrap();

    let path = file.to_string_lossy().into_owned();
    t.kernel = Some(TestKernel::new(
        Plan::Custom(Arc::new(move |_| {
            let mut response = binary_file_response::new(
                FileArgument::Path(path.clone().into_bytes()),
                200,
                [("Content-Type", "text/plain")],
                true,
                None,
                false,
                false,
            )
            .unwrap();
            response.set_max_age(10).unwrap();
            response
        })),
        None,
    ));

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    t.assert_trace_not_contains("fresh");
    assert!(t.response().with(|r| r.binary_file().is_some()));

    assert_eq!(b"Hello World".to_vec(), send_content(t.response()));

    std::fs::remove_file(&file).unwrap();
}

/// A mocked `HttpKernelInterface` whose `handle()` calls a closure.
struct ClosureKernel {
    handle: Box<dyn Fn(&RequestHandle) -> ResponseHandle + Send + Sync>,
    calls: AtomicUsize,
}

impl ClosureKernel {
    fn new(handle: impl Fn(&RequestHandle) -> ResponseHandle + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            handle: Box::new(handle),
            calls: AtomicUsize::new(0),
        })
    }
}

impl HttpKernelInterface for ClosureKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok((self.handle)(request))
    }
}

/// `new StreamedResponse(static function () { echo 'Hello World'; }, 200,
/// ['Cache-Control' => 'public, max-age=300'])`.
fn hello_streamed() -> ResponseHandle {
    Handle::new(
        streamed_response::new(
            CallbackOrChunks::Callback(Arc::new(|| {
                streamed_response::echo("Hello World");
                Ok(())
            })),
            200,
            ResponseHeaderBag::new([("Cache-Control", "public, max-age=300")]).unwrap(),
        )
        .unwrap(),
    )
}

/// `current($cache->getTraces())`.
fn current_traces(cache: &HttpCache) -> Vec<&'static str> {
    cache
        .get_traces()
        .into_iter()
        .next()
        .map_or_else(Vec::new, |(_, events)| events)
}

#[test]
fn testDoesNotCacheStreamedResponses() {
    let t = test();
    let kernel = ClosureKernel::new(|_| hello_streamed());

    let cache = HttpCache::new(kernel.clone(), t.create_store(), None, Options::default());

    let response = cache
        .handle_request(&crate::http_cache::create("/"), MAIN_REQUEST, true)
        .unwrap();
    assert_eq!(vec!["miss"], current_traces(&cache));
    assert!(!response.with(|r| r.headers().has("Age")));

    cache
        .handle_request(&crate::http_cache::create("/"), MAIN_REQUEST, true)
        .unwrap();
    assert_eq!(vec!["miss"], current_traces(&cache));
    // $kernel->expects($this->exactly(2))
    assert_eq!(2, kernel.calls.load(Ordering::SeqCst));
}

#[test]
fn testTracesStoreWhenTheStoreDigestsAResponseWithoutContent() {
    let _t = test();
    let kernel = ClosureKernel::new(|_| hello_streamed());

    let store = Arc::new(StubStore {
        write: Some(Box::new(|_, response| {
            response.with_mut(|r| {
                r.headers_mut()
                    .set(b"X-Content-Digest", "en-digest", true)
                    .unwrap();
            });
        })),
        ..StubStore::default()
    });

    let cache = HttpCache::new(kernel, store.clone(), None, Options::default());
    let response = cache
        .handle_request(&crate::http_cache::create("/"), MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(vec!["miss", "store"], current_traces(&cache));
    assert!(response.with(|r| r.headers().has("Age")));
    // $store->expects($this->once())->method('write')
    assert_eq!(1, store.writes.load(Ordering::SeqCst));
}

#[test]
fn testCachesResponsesWithExplicitNoCacheDirective() {
    let mut t = test();
    let time = rfc2822(clock::time() + 5);
    t.set_next_response(
        200,
        &[("Expires", &time), ("Cache-Control", "public, no-cache")],
        "Hello World",
    );

    t.request("GET", "/");
    t.assert_trace_contains("store");
    assert!(t.has_header("Age"));
}

#[test]
fn testRevalidatesResponsesWithNoCacheDirectiveEvenIfFresh() {
    let mut t = test();
    t.set_next_response(
        200,
        &[
            ("Cache-Control", "public, no-cache, max-age=10"),
            ("ETag", "some-etag"),
        ],
        "OK",
    );
    t.request("GET", "/"); // warm the cache

    clock::sleep(5);

    t.set_next_response(
        304,
        &[
            ("Cache-Control", "public, no-cache, max-age=10"),
            ("ETag", "some-etag"),
        ],
        "Hello World",
    );
    t.request("GET", "/");

    t.assert_http_kernel_is_called(); // no-cache -> MUST have revalidated at origin
    t.assert_trace_contains("valid");
    assert_eq!("OK", t.content());
    assert_eq!(0, t.response().with(|r| r.get_age().unwrap()));
}

/// The assertions shared by the tests that cache a response on a miss.
fn assert_cached_on_miss(t: &Test) {
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    assert!(t.header("Date").is_some());
    assert!(t.header("X-Content-Digest").is_some());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");

    let values = t.get_meta_storage_values();
    assert_eq!(1, values.len());
}

#[test]
fn testCachesResponsesWithAnExpirationHeader() {
    let mut t = test();
    let time = rfc2822(clock::time() + 5);
    t.set_next_response(
        200,
        &[("Cache-Control", "public"), ("Expires", &time)],
        "Hello World",
    );

    t.request("GET", "/");
    assert_cached_on_miss(&t);
}

#[test]
fn testCachesResponsesWithAMaxAgeDirective() {
    let mut t = test();
    t.set_next_response(
        200,
        &[("Cache-Control", "public, max-age=5")],
        "Hello World",
    );

    t.request("GET", "/");
    assert_cached_on_miss(&t);
}

#[test]
fn testCachesResponsesWithASMaxAgeDirective() {
    let mut t = test();
    t.set_next_response(200, &[("Cache-Control", "s-maxage=5")], "Hello World");

    t.request("GET", "/");
    assert_cached_on_miss(&t);
}

#[test]
fn testCachesResponsesWithALastModifiedValidatorButNoFreshnessInformation() {
    let mut t = test();
    let time = rfc2822(clock::time());
    t.set_next_response(
        200,
        &[("Cache-Control", "public"), ("Last-Modified", &time)],
        "Hello World",
    );

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
}

#[test]
fn testCachesResponsesWithAnETagValidatorButNoFreshnessInformation() {
    let mut t = test();
    t.set_next_response(
        200,
        &[("Cache-Control", "public"), ("ETag", "\"123456\"")],
        "Hello World",
    );

    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
}

/// `strtotime($response->headers->get('Date'))`.
fn date_of(response: &ResponseHandle) -> i64 {
    response.with(|r| r.get_date().unwrap().unwrap().format("U").parse().unwrap())
}

/// The second request of the tests that hit a cached response.
fn assert_hit(t: &mut Test) {
    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    assert!(date_of(&t.responses[0]) - date_of(t.response()) < 2);
    assert!(t.age_header() > 0);
    assert!(t.header("X-Content-Digest").is_some());
    t.assert_trace_contains("fresh");
    t.assert_trace_not_contains("store");
    assert_eq!("Hello World", t.content());
}

/// The first request of the tests that hit a cached response.
fn assert_miss_stored(t: &mut Test) {
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert!(t.header("Date").is_some());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    assert_eq!("Hello World", t.content());
}

#[test]
fn testHitsCachedResponsesWithExpiresHeader() {
    let mut t = test();
    let time1 = rfc2822(clock::time() - 5);
    let time2 = rfc2822(clock::time() + 5);
    t.set_next_response(
        200,
        &[
            ("Cache-Control", "public"),
            ("Date", &time1),
            ("Expires", &time2),
        ],
        "Hello World",
    );

    assert_miss_stored(&mut t);
    assert_hit(&mut t);
}

#[test]
fn testHitsCachedResponseWithMaxAgeDirective() {
    let mut t = test();
    let time = rfc2822(clock::time() - 5);
    t.set_next_response(
        200,
        &[("Date", &time), ("Cache-Control", "public, max-age=10")],
        "Hello World",
    );

    assert_miss_stored(&mut t);
    assert_hit(&mut t);
}

#[test]
fn testDegradationWhenCacheLocked() {
    if cfg!(windows) {
        // markTestSkipped: Skips on windows to avoid permissions issues.
        return;
    }
    let mut t = test();
    t.cache_config.stale_while_revalidate = 10;

    // The presence of Last-Modified makes this cacheable (because Response::isValidateable() then).
    t.set_next_response(
        200,
        &[
            ("Cache-Control", "public, s-maxage=5"),
            ("Last-Modified", "some while ago"),
        ],
        "Old response",
    );
    t.request("GET", "/"); // warm the cache

    // Now, lock the cache
    let concurrent_request = crate::http_cache::create("/");
    let locking_store = t.store.clone().unwrap();
    assert_eq!(
        Lock::Acquired,
        locking_store.lock(&concurrent_request).unwrap()
    );

    // After 10s, the cached response has become stale. Yet, we're still within the "stale_while_revalidate"
    // timeout so we may serve the stale response.
    clock::sleep(10);

    t.store = Some(t.create_store()); // create another store instance that does not hold the current lock
    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("stale-while-revalidate");
    assert_eq!("Old response", t.content());

    // Another 10s later, stale_while_revalidate is over. Resort to serving the old response, but
    // do so with a "server unavailable" message.
    clock::sleep(10);

    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(503, t.status());
    assert_eq!("Old response", t.content());
    drop(locking_store);
}

#[test]
fn testDegradationWhenCacheLockedWithEsi() {
    if cfg!(windows) {
        // markTestSkipped: Skips on windows to avoid permissions issues.
        return;
    }
    let mut t = test();
    t.cache_config.stale_while_revalidate = 0;

    t.set_next_responses(vec![
        next(
            200,
            "Old response <esi:include src=\"/foo\" />",
            &[
                ("Cache-Control", "public, s-maxage=5"),
                ("Surrogate-Control", "content=\"ESI/1.0\""),
                ("Last-Modified", "some while ago"),
            ],
        ),
        next(
            200,
            "with fragment",
            &[("Cache-Control", "public, s-maxage=60")],
        ),
    ]);
    t.request_esi("GET", "/"); // warm the cache
    assert_eq!("Old response with fragment", t.content());

    // Now, lock the cache
    let concurrent_request = crate::http_cache::create("/");
    let locking_store = t.store.clone().unwrap();
    assert_eq!(
        Lock::Acquired,
        locking_store.lock(&concurrent_request).unwrap()
    );

    clock::sleep(10);

    t.store = Some(t.create_store()); // create another store instance that does not hold the current lock
    t.request_esi("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(503, t.status());
    assert_eq!(Some("10"), t.header("Retry-After").as_deref());
    assert_eq!("Old response with fragment", t.content());
    drop(locking_store);
}

/// The anonymous `Store` subclass of
/// `testHitBackendOnlyOnceWhenCacheWasLocked`: locked at the first
/// attempt, `isLocked()` always false.
struct LockedOnceStore {
    store: Store,
    has_lock: AtomicBool,
}

impl StoreInterface for LockedOnceStore {
    fn lookup(&self, request: &RequestHandle) -> Result<Option<ResponseHandle>, Throwable> {
        self.store.lookup(request)
    }

    fn write(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<PhpString, Throwable> {
        self.store.write(request, response)
    }

    fn invalidate(&self, request: &RequestHandle) -> Result<(), Throwable> {
        self.store.invalidate(request)
    }

    fn lock(&self, _request: &RequestHandle) -> Result<Lock, Throwable> {
        let has_lock = self.has_lock.swap(true, Ordering::SeqCst);
        Ok(if has_lock {
            Lock::Acquired
        } else {
            Lock::Refused
        })
    }

    fn unlock(&self, request: &RequestHandle) -> Result<bool, Throwable> {
        self.store.unlock(request)
    }

    fn is_locked(&self, _request: &RequestHandle) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn purge(&self, url: &[u8]) -> Result<bool, Throwable> {
        self.store.purge(url)
    }

    fn cleanup(&self) -> Result<(), Throwable> {
        self.store.cleanup()
    }
}

#[test]
fn testHitBackendOnlyOnceWhenCacheWasLocked() {
    let mut t = test();
    // Disable stale-while-revalidate, it circumvents waiting for the lock
    t.cache_config.stale_while_revalidate = 0;

    t.set_next_responses(vec![
        next(
            200,
            "initial response",
            &[
                ("Cache-Control", "public, no-cache"),
                ("Last-Modified", "some while ago"),
            ],
        ),
        next(
            304,
            "",
            &[
                ("Cache-Control", "public, no-cache"),
                ("Last-Modified", "some while ago"),
            ],
        ),
        next(
            500,
            "The backend should not be called twice during revalidation",
            &[],
        ),
    ]);

    t.request("GET", "/"); // warm the cache

    // Use a store that simulates a cache entry being locked upon first attempt
    t.store = Some(Arc::new(LockedOnceStore {
        store: Store::new(t.dir.path(), None).unwrap(),
        has_lock: AtomicBool::new(false),
    }));

    t.request("GET", "/"); // hit the cache with simulated lock/concurrency block

    assert_eq!(200, t.status());
    assert_eq!("initial response", t.content());

    assert_eq!(
        vec!["waiting", "stale", "valid", "store"],
        current_traces(t.cache())
    );
}

#[test]
fn testTraceAddedWhenCacheLocked() {
    let mut t = test();
    // Disable stale-while-revalidate, which circumvents blocking access
    t.cache_config.stale_while_revalidate = 0;

    // The presence of Last-Modified makes this cacheable
    t.set_next_response(
        200,
        &[
            ("Cache-Control", "public, no-cache"),
            ("Last-Modified", "some while ago"),
        ],
        "Old response",
    );
    t.request("GET", "/"); // warm the cache

    let primed_store = t.create_store();

    // Assume the cache is locked at the first attempt, but immediately treat the lock as released afterwards
    t.store = Some(Arc::new(StubStore {
        lookup: Some(primed_store),
        locks: Mutex::new(VecDeque::from([Lock::Refused, Lock::Acquired])),
        ..StubStore::default()
    }));

    t.request("GET", "/");

    t.assert_trace_contains("waiting");
}

#[test]
fn testHitsCachedResponseWithSMaxAgeDirective() {
    let mut t = test();
    let time = rfc2822(clock::time() - 5);
    t.set_next_response(
        200,
        &[("Date", &time), ("Cache-Control", "s-maxage=10, max-age=0")],
        "Hello World",
    );

    assert_miss_stored(&mut t);
    assert_hit(&mut t);
}

/// `assertMatchesRegularExpression('/s-maxage=10/', Cache-Control)` and
/// its `(2|3)` form.
fn assert_s_maxage(t: &Test, values: &[&str]) {
    let cache_control = t.header("Cache-Control").unwrap();
    assert!(
        values
            .iter()
            .any(|v| cache_control.contains(&format!("s-maxage={v}"))),
        "{cache_control:?}"
    );
}

#[test]
fn testAssignsDefaultTtlWhenResponseHasNoFreshnessInformation() {
    let mut t = test();
    t.set_default_response();

    t.cache_config.default_ttl = 10;
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    assert_eq!("Hello World", t.content());
    assert_s_maxage(&t, &["10"]);

    t.cache_config.default_ttl = 10;
    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("fresh");
    t.assert_trace_not_contains("store");
    assert_eq!("Hello World", t.content());
    assert_s_maxage(&t, &["10"]);
}

/// The first two requests of the default-TTL tests that then expire the
/// cache.
fn default_ttl_primed(t: &mut Test, check_second_s_maxage: bool) {
    t.set_default_response();

    t.cache_config.default_ttl = 2;
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    assert_eq!("Hello World", t.content());
    assert_s_maxage(t, &["2", "3"]);

    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("fresh");
    t.assert_trace_not_contains("store");
    assert_eq!("Hello World", t.content());
    if check_second_s_maxage {
        assert_s_maxage(t, &["2", "3"]);
    }

    // expires the cache
    t.rewrite_stored_header("date", &rfc2822(clock::time() - 5));
}

#[test]
fn testAssignsDefaultTtlWhenResponseHasNoFreshnessInformationAndAfterTtlWasExpired() {
    let mut t = test();
    default_ttl_primed(&mut t, true);

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("invalid");
    t.assert_trace_contains("store");
    assert_eq!("Hello World", t.content());
    assert_s_maxage(&t, &["2", "3"]);

    t.set_default_response();

    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("fresh");
    t.assert_trace_not_contains("store");
    assert_eq!("Hello World", t.content());
    assert_s_maxage(&t, &["2", "3"]);
}

#[test]
fn testAssignsDefaultTtlWhenResponseHasNoFreshnessInformationAndAfterTtlWasExpiredWithStatus304() {
    let mut t = test();
    default_ttl_primed(&mut t, false);

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("valid");
    t.assert_trace_contains("store");
    t.assert_trace_not_contains("miss");
    assert_eq!("Hello World", t.content());
    assert_s_maxage(&t, &["2", "3"]);

    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("fresh");
    t.assert_trace_not_contains("store");
    assert_eq!("Hello World", t.content());
    assert_s_maxage(&t, &["2", "3"]);
}

#[test]
fn testDoesNotAssignDefaultTtlWhenResponseHasMustRevalidateDirective() {
    let mut t = test();
    t.set_next_response(200, &[("Cache-Control", "must-revalidate")], "Hello World");

    t.cache_config.default_ttl = 10;
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    t.assert_trace_contains("miss");
    t.assert_trace_not_contains("store");
    assert!(!t.header("Cache-Control").unwrap().contains("s-maxage"));
    assert_eq!("Hello World", t.content());
}

#[test]
fn testFetchesFullResponseWhenCacheStaleAndNoValidatorsPresent() {
    let mut t = test();
    let time = rfc2822(clock::time() + 5);
    t.set_next_response(
        200,
        &[("Cache-Control", "public"), ("Expires", &time)],
        "Hello World",
    );

    // build initial request
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert!(t.header("Date").is_some());
    assert!(t.header("X-Content-Digest").is_some());
    assert!(t.header("Age").is_some());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    assert_eq!("Hello World", t.content());

    // go in and play around with the cached metadata directly ...
    t.rewrite_stored_header("expires", &rfc2822(clock::time()));

    // build subsequent request; should be found but miss due to freshness
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert!(t.age_header() <= 1);
    assert!(t.header("X-Content-Digest").is_some());
    t.assert_trace_contains("stale");
    t.assert_trace_not_contains("fresh");
    t.assert_trace_not_contains("miss");
    t.assert_trace_contains("store");
    assert_eq!("Hello World", t.content());
}

/// `$response->headers->set($key, $value)`.
fn set(response: &mut Response, key: &str, value: &str) {
    response
        .headers_mut()
        .set(key.as_bytes(), value, true)
        .unwrap();
}

/// `$request->headers->get($key)`.
fn request_header(request: &RequestHandle, key: &str) -> Option<String> {
    request.with(|r| {
        r.headers()
            .get(key, None)
            .map(|v| v.to_string_lossy().into_owned())
    })
}

/// `$request->getMethod()`.
fn method_of(request: &RequestHandle) -> String {
    request.with_mut(|r| r.get_method().unwrap().to_string_lossy().into_owned())
}

/// `$response->setStatusCode(304); $response->setContent('')`.
fn not_modified(response: &mut Response) {
    response.set_status_code(304, None).unwrap();
    response.set_content(Some(PhpString::from(""))).unwrap();
}

#[test]
fn testValidatesCachedResponsesWithLastModifiedAndNoFreshnessInformation() {
    let mut t = test();
    let time = rfc2822(clock::time());
    t.customize(200, &[], "Hello World", move |request, response| {
        set(response, "Cache-Control", "public");
        set(response, "Last-Modified", &time);
        if request_header(request, "IF_MODIFIED_SINCE").as_deref() == Some(time.as_str()) {
            not_modified(response);
        }
    });

    // build initial request
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert!(t.header("Last-Modified").is_some());
    assert!(t.header("X-Content-Digest").is_some());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    t.assert_trace_not_contains("stale");

    // build subsequent request; should be found but miss due to freshness
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert!(t.header("Last-Modified").is_some());
    assert!(t.header("X-Content-Digest").is_some());
    assert!(t.age_header() <= 1);
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("valid");
    t.assert_trace_contains("store");
    t.assert_trace_not_contains("miss");
}

#[test]
fn testValidatesCachedResponsesUseSameHttpMethod() {
    let mut t = test();
    t.customize(200, &[], "Hello World", |request, _| {
        assert_eq!("OPTIONS", method_of(request));
    });

    // build initial request
    t.request("OPTIONS", "/");

    // build subsequent request
    t.request("OPTIONS", "/");
}

#[test]
fn testValidatesCachedResponsesWithETagAndNoFreshnessInformation() {
    let mut t = test();
    t.customize(200, &[], "Hello World", |request, response| {
        assert!(!request.with(|r| r.headers().has("If-Modified-Since")));
        set(response, "Cache-Control", "public");
        set(response, "ETag", "\"12345\"");
        if response
            .get_etag()
            .map(|e| e.to_string_lossy().into_owned())
            == request_header(request, "IF_NONE_MATCH")
        {
            not_modified(response);
        }
    });

    // build initial request
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert!(t.header("ETag").is_some());
    assert!(t.header("X-Content-Digest").is_some());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");

    // build subsequent request; should be found but miss due to freshness
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert!(t.header("ETag").is_some());
    assert!(t.header("X-Content-Digest").is_some());
    assert!(t.age_header() <= 1);
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("valid");
    t.assert_trace_contains("store");
    t.assert_trace_not_contains("miss");
}

#[test]
fn testServesResponseWhileFreshAndRevalidatesWithLastModifiedInformation() {
    let mut t = test();
    let time = rfc2822(clock::time());

    let last_modified = time.clone();
    t.customize(200, &[], "Hello World", move |_, response| {
        response.set_shared_max_age(10).unwrap();
        set(response, "Last-Modified", &last_modified);
    });

    // prime the cache
    t.request("GET", "/");

    // next request before s-maxage has expired: Serve from cache
    // without hitting the backend
    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("fresh");

    clock::sleep(15); // expire the cache

    t.customize(304, &[], "", move |request, _| {
        assert_eq!(
            Some(time.as_str()),
            request_header(request, "IF_MODIFIED_SINCE").as_deref()
        );
    });

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("valid");
}

#[test]
fn testReplacesCachedResponsesWhenValidationResultsInNon304Response() {
    let mut t = test();
    let time = rfc2822(clock::time());
    let count = Arc::new(AtomicUsize::new(0));
    let counter = count.clone();
    t.customize(200, &[], "Hello World", move |_, response| {
        set(response, "Last-Modified", &time);
        set(response, "Cache-Control", "public");
        match counter.fetch_add(1, Ordering::SeqCst) + 1 {
            1 => {
                response
                    .set_content(Some(PhpString::from("first response")))
                    .unwrap();
            }
            2 => {
                response
                    .set_content(Some(PhpString::from("second response")))
                    .unwrap();
            }
            3 => {
                response.set_content(Some(PhpString::from(""))).unwrap();
                response.set_status_code(304, None).unwrap();
            }
            _ => {}
        }
    });

    // first request should fetch from backend and store in cache
    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("first response", t.content());

    // second request is validated, is invalid, and replaces cached entry
    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("second response", t.content());

    // third response is validated, valid, and returns cached entry
    t.request("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("second response", t.content());

    assert_eq!(3, count.load(Ordering::SeqCst));
}

#[test]
fn testPassesHeadRequestsThroughDirectlyOnPass() {
    let mut t = test();
    t.customize(200, &[], "Hello World", |request, response| {
        response.set_content(Some(PhpString::from(""))).unwrap();
        response.set_status_code(200, None).unwrap();
        assert_eq!("HEAD", method_of(request));
    });

    t.request_server("HEAD", "/", &[("HTTP_EXPECT", "something ...")]);
    t.assert_http_kernel_is_called();
    assert_eq!("", t.content());
}

#[test]
fn testUsesCacheToRespondToHeadRequestsWhenFresh() {
    let mut t = test();
    t.customize(200, &[], "Hello World", |request, response| {
        set(response, "Cache-Control", "public, max-age=10");
        response
            .set_content(Some(PhpString::from("Hello World")))
            .unwrap();
        response.set_status_code(200, None).unwrap();
        assert_ne!("HEAD", method_of(request));
    });

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!("Hello World", t.content());

    t.request("HEAD", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    assert_eq!("", t.content());
    assert_eq!(
        Some("Hello World".len().to_string()),
        t.header("Content-Length")
    );
}

#[test]
fn testSendsNoContentWhenFresh() {
    let mut t = test();
    let time = rfc2822(clock::time());
    let last_modified = time.clone();
    t.customize(200, &[], "Hello World", move |_, response| {
        set(response, "Cache-Control", "public, max-age=10");
        set(response, "Last-Modified", &last_modified);
    });

    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!("Hello World", t.content());

    t.request_server("GET", "/", &[("HTTP_IF_MODIFIED_SINCE", &time)]);
    t.assert_http_kernel_is_not_called();
    assert_eq!(304, t.status());
    assert_eq!("", t.content());
}

#[test]
fn testInvalidatesCachedResponsesOnPost() {
    let mut t = test();
    t.customize(200, &[], "Hello World", |request, response| {
        let method = method_of(request);
        if method == "GET" {
            response.set_status_code(200, None).unwrap();
            set(response, "Cache-Control", "public, max-age=500");
            response
                .set_content(Some(PhpString::from("Hello World")))
                .unwrap();
        } else if method == "POST" {
            response.set_status_code(303, None).unwrap();
            set(response, "Location", "/");
            response.headers_mut().remove("Cache-Control");
            response.set_content(Some(PhpString::from(""))).unwrap();
        }
    });

    // build initial request to enter into the cache
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");

    // make sure it is valid
    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("fresh");

    // now POST to same URL
    t.request("POST", "/helloworld");
    t.assert_http_kernel_is_called();
    assert_eq!(Some("/"), t.header("Location").as_deref());
    t.assert_trace_contains("invalidate");
    t.assert_trace_contains("pass");
    assert_eq!("", t.content());

    // now make sure it was actually invalidated
    t.request("GET", "/");
    t.assert_http_kernel_is_called();
    assert_eq!(200, t.status());
    assert_eq!("Hello World", t.content());
    t.assert_trace_contains("stale");
    t.assert_trace_contains("invalid");
    t.assert_trace_contains("store");
}

/// The customizer of the `Vary` tests: the user agent as the content and
/// a response count.
fn vary_counter() -> impl Fn(&RequestHandle, &mut Response) + use<> {
    let count = Arc::new(AtomicUsize::new(0));
    move |request, response| {
        set(response, "Vary", "Accept User-Agent Foo");
        set(response, "Cache-Control", "public, max-age=10");
        let count = count.fetch_add(1, Ordering::SeqCst) + 1;
        set(response, "X-Response-Count", &count.to_string());
        let agent = request_header(request, "USER_AGENT");
        response.set_content(agent.map(PhpString::from)).unwrap();
    }
}

#[test]
fn testServesFromCacheWhenHeadersMatch() {
    let mut t = test();
    t.customize(
        200,
        &[("Cache-Control", "max-age=10000")],
        "",
        vary_counter(),
    );

    let server = [("HTTP_ACCEPT", "text/html"), ("HTTP_USER_AGENT", "Bob/1.0")];
    t.request_server("GET", "/", &server);
    assert_eq!(200, t.status());
    assert_eq!("Bob/1.0", t.content());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");

    t.request_server("GET", "/", &server);
    assert_eq!(200, t.status());
    assert_eq!("Bob/1.0", t.content());
    t.assert_trace_contains("fresh");
    t.assert_trace_not_contains("store");
    assert!(t.header("X-Content-Digest").is_some());
}

#[test]
fn testStoresMultipleResponsesWhenHeadersDiffer() {
    let mut t = test();
    t.customize(
        200,
        &[("Cache-Control", "max-age=10000")],
        "",
        vary_counter(),
    );

    let bob1 = [("HTTP_ACCEPT", "text/html"), ("HTTP_USER_AGENT", "Bob/1.0")];
    let bob2 = [("HTTP_ACCEPT", "text/html"), ("HTTP_USER_AGENT", "Bob/2.0")];
    t.request_server("GET", "/", &bob1);
    assert_eq!(200, t.status());
    assert_eq!("Bob/1.0", t.content());
    assert_eq!(Some("1"), t.header("X-Response-Count").as_deref());

    t.request_server("GET", "/", &bob2);
    assert_eq!(200, t.status());
    t.assert_trace_contains("miss");
    t.assert_trace_contains("store");
    assert_eq!("Bob/2.0", t.content());
    assert_eq!(Some("2"), t.header("X-Response-Count").as_deref());

    t.request_server("GET", "/", &bob1);
    t.assert_trace_contains("fresh");
    assert_eq!("Bob/1.0", t.content());
    assert_eq!(Some("1"), t.header("X-Response-Count").as_deref());

    t.request_server("GET", "/", &bob2);
    t.assert_trace_contains("fresh");
    assert_eq!("Bob/2.0", t.content());
    assert_eq!(Some("2"), t.header("X-Response-Count").as_deref());

    t.request_server("GET", "/", &[("HTTP_USER_AGENT", "Bob/2.0")]);
    t.assert_trace_contains("miss");
    assert_eq!("Bob/2.0", t.content());
    assert_eq!(Some("3"), t.header("X-Response-Count").as_deref());
}

#[test]
fn testShouldCatchExceptions() {
    let mut t = test();
    t.catch_exceptions(true);

    t.set_default_response();
    t.request("GET", "/");

    t.assert_exceptions_are_caught();
}

#[test]
fn testShouldCatchExceptionsWhenReloadingAndNoCacheRequest() {
    let mut t = test();
    t.catch_exceptions(true);

    t.set_default_response();
    t.cache_config.allow_reload = true;
    t.request_with("GET", "/", &[], &[], false, &[("Pragma", "no-cache")]);

    t.assert_exceptions_are_caught();
}

#[test]
fn testShouldNotCatchExceptions() {
    let mut t = test();
    t.catch_exceptions(false);

    t.set_default_response();
    t.request("GET", "/");

    t.assert_exceptions_are_not_caught();
}

#[test]
fn testEsiCacheSendsTheLowestTtl() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "<esi:include src=\"/foo\" /> <esi:include src=\"/bar\" />",
            &[
                ("Cache-Control", "s-maxage=300"),
                ("Surrogate-Control", "content=\"ESI/1.0\""),
            ],
        ),
        next(200, "Hello World!", &[("Cache-Control", "s-maxage=200")]),
        next(
            200,
            "My name is Bobby.",
            &[("Cache-Control", "s-maxage=100")],
        ),
    ]);

    t.request_esi("GET", "/");
    assert_eq!("Hello World! My name is Bobby.", t.content());

    assert_eq!(Some(100), t.ttl());
}

#[test]
fn testEsiCacheSendsTheLowestTtlForHeadRequests() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "I am a long-lived main response, but I embed a short-lived resource: <esi:include src=\"/foo\" />",
            &[("Cache-Control", "s-maxage=300"), ("Surrogate-Control", "content=\"ESI/1.0\"")],
        ),
        next(200, "I am a short-lived resource", &[("Cache-Control", "s-maxage=100")]),
    ]);

    t.request_esi("HEAD", "/");

    assert_eq!("", t.content());
    assert_eq!(Some(100), t.ttl());
}

/// `$response->getLastModified()->format(\DATE_RFC2822)`.
fn last_modified(t: &Test) -> String {
    t.response()
        .with(|r| r.get_last_modified().unwrap().unwrap().format(DATE_RFC2822))
}

/// The main response of the ESI revalidation tests.
fn esi_main(cache_control: &str, last_modified: &str) -> Next {
    next(
        200,
        "main <esi:include src=\"/foo\" />",
        &[
            ("Cache-Control", cache_control),
            ("Surrogate-Control", "content=\"ESI/1.0\""),
            ("Last-Modified", last_modified),
        ],
    )
}

#[test]
fn testEsiCacheIncludesEmbeddedResponseContentWhenMainResponseFailsRevalidationAndEmbeddedResponseIsFresh()
 {
    let mut t = test();
    t.set_next_responses(vec![
        esi_main("s-maxage=0", "Mon, 12 Aug 2024 10:00:00 +0000"), // goes stale immediately
        next(
            200,
            "embedded",
            &[
                ("Cache-Control", "s-maxage=10"), // stays fresh
                ("Last-Modified", "Mon, 12 Aug 2024 10:05:00 +0000"),
            ],
        ),
    ]);

    // prime the cache
    t.request_esi("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("main embedded", t.content());
    assert_eq!("Mon, 12 Aug 2024 10:05:00 +0000", last_modified(&t)); // max of both values

    t.set_next_responses(vec![
        // On the next request, the main response has an updated Last-Modified (main page was modified)...
        esi_main("s-maxage=0", "Mon, 12 Aug 2024 10:10:00 +0000"),
        // no revalidation request happens for the embedded response, since it is still fresh
    ]);

    // Re-request with Last-Modified time that we received when the cache was primed
    t.request_with(
        "GET",
        "/",
        &[("HTTP_IF_MODIFIED_SINCE", "Mon, 12 Aug 2024 10:05:00 +0000")],
        &[],
        true,
        &[],
    );

    assert_eq!(200, t.status());

    // The cache should use the content ("embedded") from the cached entry
    assert_eq!("main embedded", t.content());

    assert_eq!(vec!["stale", "invalid", "store"], t.traces_of("GET /"));

    // The embedded resource was still fresh
    assert_eq!(vec!["fresh"], t.traces_of("GET /foo"));
}

#[test]
fn testEsiCacheIncludesEmbeddedResponseContentWhenMainResponseFailsRevalidationAndEmbeddedResponseIsValid()
 {
    let mut t = test();
    t.set_next_responses(vec![
        esi_main("s-maxage=0", "Mon, 12 Aug 2024 10:00:00 +0000"), // goes stale immediately
        next(
            200,
            "embedded",
            &[
                ("Cache-Control", "s-maxage=0"), // goes stale immediately
                ("Last-Modified", "Mon, 12 Aug 2024 10:05:00 +0000"),
            ],
        ),
    ]);

    // prime the cache
    t.request_esi("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("main embedded", t.content());
    assert_eq!("Mon, 12 Aug 2024 10:05:00 +0000", last_modified(&t)); // max of both values

    t.set_next_responses(vec![
        // On the next request, the main response has an updated Last-Modified (main page was modified)...
        esi_main("s-maxage=0", "Mon, 12 Aug 2024 10:10:00 +0000"),
        // We have a stale cache entry for the embedded response which will be revalidated.
        // Let's assume the resource did not change, so the controller sends a 304 without content body.
        next(304, "", &[("Cache-Control", "s-maxage=0")]),
    ]);

    // Re-request with Last-Modified time that we received when the cache was primed
    t.request_with(
        "GET",
        "/",
        &[("HTTP_IF_MODIFIED_SINCE", "Mon, 12 Aug 2024 10:05:00 +0000")],
        &[],
        true,
        &[],
    );

    assert_eq!(200, t.status());

    // The cache should use the content ("embedded") from the cached entry
    assert_eq!("main embedded", t.content());

    assert_eq!(vec!["stale", "invalid", "store"], t.traces_of("GET /"));

    // Check that the embedded resource was successfully revalidated
    assert_eq!(vec!["stale", "valid", "store"], t.traces_of("GET /foo"));
}

#[test]
fn testEsiCacheIncludesEmbeddedResponseContentWhenMainAndEmbeddedResponseAreFresh() {
    let mut t = test();
    t.set_next_responses(vec![
        esi_main("s-maxage=10", "Mon, 12 Aug 2024 10:05:00 +0000"),
        next(
            200,
            "embedded",
            &[
                ("Cache-Control", "s-maxage=10"),
                ("Last-Modified", "Mon, 12 Aug 2024 10:00:00 +0000"),
            ],
        ),
    ]);

    // prime the cache
    t.request_esi("GET", "/");
    assert_eq!(200, t.status());
    assert_eq!("main embedded", t.content());
    assert_eq!("Mon, 12 Aug 2024 10:05:00 +0000", last_modified(&t));

    // Assume that a client received 'Mon, 12 Aug 2024 10:00:00 +0000' as last-modified information in the past. This may, for example,
    // be the case when the "main" response at that point had an older Last-Modified time, so the embedded response's Last-Modified time
    // governed the result for the combined response. In other words, the client received a Last-Modified time that still validates the
    // embedded response as of now, but no longer matches the Last-Modified time of the "main" resource.
    // Now this client does a revalidation request.
    t.request_with(
        "GET",
        "/",
        &[("HTTP_IF_MODIFIED_SINCE", "Mon, 12 Aug 2024 10:00:00 +0000")],
        &[],
        true,
        &[],
    );

    assert_eq!(200, t.status());

    // The cache should use the content ("embedded") from the cached entry
    assert_eq!("main embedded", t.content());

    assert_eq!(vec!["fresh"], t.traces_of("GET /"));

    // Check that the embedded resource was successfully revalidated
    assert_eq!(vec!["fresh"], t.traces_of("GET /foo"));
}

/// `$this->response->headers->hasCacheControlDirective($directive)`.
fn has_directive(t: &Test, directive: &str) -> bool {
    t.response()
        .with(|r| r.headers().has_cache_control_directive(directive))
}

#[test]
fn testEsiCacheForceValidation() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "<esi:include src=\"/foo\" /> <esi:include src=\"/bar\" />",
            &[
                ("Cache-Control", "s-maxage=300"),
                ("Surrogate-Control", "content=\"ESI/1.0\""),
            ],
        ),
        next(200, "Hello World!", &[("ETag", "foobar")]),
        next(
            200,
            "My name is Bobby.",
            &[("Cache-Control", "s-maxage=100")],
        ),
    ]);

    t.request_esi("GET", "/");
    assert_eq!("Hello World! My name is Bobby.", t.content());
    assert_eq!(None, t.ttl());
    assert!(has_directive(&t, "private"));
    assert!(has_directive(&t, "no-cache"));
}

#[test]
fn testEsiCacheForceValidationForHeadRequests() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "I am the main response and use expiration caching, but I embed another resource: <esi:include src=\"/foo\" />",
            &[("Cache-Control", "s-maxage=300"), ("Surrogate-Control", "content=\"ESI/1.0\"")],
        ),
        next(200, "I am the embedded resource and use validation caching", &[("ETag", "foobar")]),
    ]);

    t.request_esi("HEAD", "/");

    // The response has been assembled from expiration and validation based resources
    // This can neither be cached nor revalidated, so it should be private/no cache
    assert_eq!("", t.content());
    assert_eq!(None, t.ttl());
    assert!(has_directive(&t, "private"));
    assert!(has_directive(&t, "no-cache"));
}

#[test]
fn testEsiRecalculateContentLengthHeader() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "<esi:include src=\"/foo\" />",
            &[
                ("Content-Length", "26"),
                ("Surrogate-Control", "content=\"ESI/1.0\""),
            ],
        ),
        next(200, "Hello World!", &[]),
    ]);

    t.request_esi("GET", "/");
    assert_eq!("Hello World!", t.content());
    assert_eq!(Some("12"), t.header("Content-Length").as_deref());
}

#[test]
fn testEsiFragmentErrorClosesTheOutputBuffer() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "Main <esi:include src=\"/foo\" />",
            &[("Surrogate-Control", "content=\"ESI/1.0\"")],
        ),
        next(500, "Broken fragment", &[]),
    ]);

    // The port has no output buffers, so ob_get_level() cannot change.
    let error = t
        .try_request_with("GET", "/", &[], &[], true, &[])
        .expect_err("The fragment error should be thrown.");
    assert!(symfony_http_kernel::exception::instance_of(
        &*error,
        "RuntimeException"
    ));
    assert_eq!(
        "Error when rendering \"http://localhost/foo\" (Status code is 500).",
        symfony_http_kernel::exception::message_of(&*error).to_string_lossy()
    );
}

#[test]
fn testEsiNestedFragmentErrorIsIgnored() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "Main <esi:include src=\"/foo\" onerror=\"continue\" /> end",
            &[("Surrogate-Control", "content=\"ESI/1.0\"")],
        ),
        next(
            200,
            "Foo <esi:include src=\"/bar\" /> foo end",
            &[("Surrogate-Control", "content=\"ESI/1.0\"")],
        ),
        next(500, "Broken fragment", &[]),
    ]);

    // The port has no output buffers, so ob_get_level() cannot change.
    t.request_esi("GET", "/");

    assert_eq!("Main  end", t.content());
}

#[test]
fn testEsiRecalculateContentLengthHeaderForHeadRequest() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "<esi:include src=\"/foo\" />",
            &[
                ("Content-Length", "26"),
                ("Surrogate-Control", "content=\"ESI/1.0\""),
            ],
        ),
        next(200, "Hello World!", &[]),
    ]);

    t.request_esi("HEAD", "/");

    // https://www.w3.org/Protocols/rfc2616/rfc2616-sec14.html#sec14.13
    // "The Content-Length entity-header field indicates the size of the entity-body,
    // in decimal number of OCTETs, sent to the recipient or, in the case of the HEAD
    // method, the size of the entity-body that would have been sent had the request
    // been a GET."
    assert_eq!("", t.content());
    assert_eq!(Some("12"), t.header("Content-Length").as_deref());
}

#[test]
fn testBackendCannotSetBodyFileHeader() {
    let mut t = test();
    let file = t.dir.0.with_extension("http_cache_local_file.txt");
    std::fs::write(&file, "contents of a local file").unwrap();

    let path = file.to_string_lossy().into_owned();
    t.set_next_response(200, &[("X-Body-File", &path)], "backend body");
    t.request("GET", "/");

    assert_eq!("backend body", t.content());
    assert!(!t.has_header("X-Body-File"));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn testBackendCannotSetBodyEvalHeader() {
    let mut t = test();
    let boundary = "b".repeat(HttpCache::BODY_EVAL_BOUNDARY_LENGTH);
    let body = format!("{boundary}start{boundary}/embedded\n\n\nend{boundary}");

    t.set_next_responses(vec![
        next(200, &body, &[("X-Body-Eval", "ESI")]),
        next(200, "embedded content", &[]),
    ]);

    t.request_esi("GET", "/");

    assert_eq!(body, t.content());
    assert!(!t.has_header("X-Body-Eval"));
}

#[test]
fn testBackendCannotSetContentDigestHeader() {
    let mut t = test();
    t.set_next_response(
        200,
        &[("X-Content-Digest", "from-the-backend")],
        "backend body",
    );
    t.request("GET", "/");

    assert_eq!("backend body", t.content());
    assert!(!t.has_header("X-Content-Digest"));
}

#[test]
fn testClientIpIsAlwaysLocalhostForForwardedRequests() {
    let mut t = test();
    t.set_default_response();
    t.request_server("GET", "/", &[("REMOTE_ADDR", "10.0.0.1")]);

    t.kernel().assert(|backend_request| {
        assert_eq!(
            Value::string("127.0.0.1"),
            backend_request.with(|r| r.server().get("REMOTE_ADDR", Value::Null))
        );
    });
}

#[rstest]
#[case::none(&[])]
#[case::other(&["10.0.0.2"])]
#[case::other_and_localhost(&["10.0.0.2", "127.0.0.1"])]
fn testHttpCacheIsSetAsATrustedProxy(#[case] existing: &[&str]) {
    let mut t = test();
    Request::set_trusted_proxies(existing.iter().copied(), Request::HEADER_X_FORWARDED_FOR)
        .unwrap();

    t.set_default_response();
    t.request_server("GET", "/", &[("REMOTE_ADDR", "10.0.0.1")]);
    let proxies = |list: Vec<PhpString>| -> Vec<String> {
        list.iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(existing, proxies(Request::get_trusted_proxies()));

    // array_unique(array_merge($existing, ['127.0.0.1']))
    let mut expected: Vec<&str> = existing.to_vec();
    if !expected.contains(&"127.0.0.1") {
        expected.push("127.0.0.1");
    }
    t.kernel().assert(|backend_request| {
        assert_eq!(expected, proxies(Request::get_trusted_proxies()));
        assert_eq!(
            Some("10.0.0.1"),
            backend_request
                .with_mut(|r| r.get_client_ip().unwrap())
                .map(|ip| ip.to_string_lossy().into_owned())
                .as_deref()
        );
    });

    Request::set_trusted_proxies(Vec::<PhpString>::new(), -1).unwrap();
}

#[rstest]
#[case::not_forwarded(None, "for=\"10.0.0.1\";host=\"localhost\";proto=http")]
#[case::one(
    Some("for=10.0.0.2"),
    "for=\"10.0.0.2\";host=\"localhost\";proto=http, for=\"10.0.0.1\""
)]
#[case::two(
    Some("for=10.0.0.2, for=10.0.0.3"),
    "for=\"10.0.0.2\";host=\"localhost\";proto=http, for=\"10.0.0.3\", for=\"10.0.0.1\""
)]
fn testForwarderHeaderForForwardedRequests(
    #[case] forwarded: Option<&str>,
    #[case] expected: &str,
) {
    let mut t = test();
    t.set_default_response();
    let mut server = vec![("REMOTE_ADDR", "10.0.0.1")];
    if let Some(forwarded) = forwarded {
        // Request::setTrustedProxies($server, -1): the array's values
        Request::set_trusted_proxies(["10.0.0.1"], -1).unwrap();
        server.push(("HTTP_FORWARDED", forwarded));
    }
    t.request_server("GET", "/", &server);

    t.kernel().assert(|backend_request| {
        assert_eq!(
            Some(expected.to_string()),
            request_header(backend_request, "Forwarded")
        );
    });

    Request::set_trusted_proxies(Vec::<PhpString>::new(), -1).unwrap();
}

/// The responses of the tests that drop validators of assembled responses.
fn esi_with_validators() -> Vec<Next> {
    let time = rfc2822(clock::time());
    vec![
        next(
            200,
            "<esi:include src=\"/hey\" />",
            &[
                ("Surrogate-Control", "content=\"ESI/1.0\""),
                ("ETag", "hey"),
                ("Last-Modified", &time),
            ],
        ),
        next(200, "Hey!", &[]),
    ]
}

#[test]
fn testEsiCacheRemoveValidationHeadersIfEmbeddedResponses() {
    let mut t = test();
    t.set_next_responses(esi_with_validators());

    t.request_esi("GET", "/");
    assert_eq!(None, t.response().with(Response::get_etag));
    assert!(
        t.response()
            .with(|r| r.get_last_modified().unwrap())
            .is_none()
    );
}

#[test]
fn testEsiCacheRemoveValidationHeadersIfEmbeddedResponsesAndHeadRequest() {
    let mut t = test();
    t.set_next_responses(esi_with_validators());

    t.request_esi("HEAD", "/");
    assert_eq!("", t.content());
    assert_eq!(None, t.response().with(Response::get_etag));
    assert!(
        t.response()
            .with(|r| r.get_last_modified().unwrap())
            .is_none()
    );
}

#[test]
fn testDoesNotCacheOptionsRequest() {
    let mut t = test();
    t.set_next_response(200, &[("Cache-Control", "public, s-maxage=60")], "get");
    t.request("GET", "/");
    t.assert_http_kernel_is_called();

    t.set_next_response(200, &[("Cache-Control", "public, s-maxage=60")], "options");
    t.request("OPTIONS", "/");
    t.assert_http_kernel_is_called();

    t.request("GET", "/");
    t.assert_http_kernel_is_not_called();
    assert_eq!("get", t.content());
}

#[test]
fn testUsesOriginalRequestForSurrogate() {
    let t = test();
    let kernel = ClosureKernel::new(|request| {
        assert_eq!(
            Value::string("127.0.0.1"),
            request.with(|r| r.server().get("REMOTE_ADDR", Value::Null))
        );
        crate::http_cache::new_response("", 200, &[])
    });
    let store: Arc<dyn StoreInterface> = Arc::new(StubStore::default());

    let cache = HttpCache::new(
        kernel.clone(),
        store,
        Some(Arc::new(Esi::new())),
        Options::default(),
    );

    let request = crate::http_cache::create("/");
    request.with_mut(|r| r.server_mut().set("REMOTE_ADDR", Value::string("10.0.0.1")));

    // Main request
    cache.handle_request(&request, MAIN_REQUEST, true).unwrap();

    // Main request was now modified by HttpCache
    // The surrogate will ask for the request using $this->cache->getRequest()
    // which MUST return the original request so the surrogate
    // can actually behave like a reverse proxy like e.g. Varnish would.
    let original = cache.get_request();
    assert_eq!(
        Some("10.0.0.1"),
        original
            .with_mut(|r| r.get_client_ip().unwrap())
            .map(|ip| ip.to_string_lossy().into_owned())
            .as_deref()
    );
    assert_eq!(
        Value::string("10.0.0.1"),
        original.with(|r| r.server().get("REMOTE_ADDR", Value::Null))
    );

    // Surrogate request
    cache.handle_request(&request, SUB_REQUEST, true).unwrap();
    // $kernel->expects($this->exactly(2))
    assert_eq!(2, kernel.calls.load(Ordering::SeqCst));
    drop(t);
}

#[test]
fn testStaleIfErrorMustNotResetLifetime() {
    let mut t = test();
    // Make sure we don't accidentally treat the response as fresh (revalidated) again
    // when stale-if-error handling kicks in.
    t.set_next_responses(vec![
        // This is cacheable and can be used in stale-if-error cases:
        next(
            200,
            "OK",
            &[
                ("Cache-Control", "public, max-age=10"),
                ("ETag", "some-etag"),
            ],
        ),
        next(500, "FAIL", &[]),
        next(500, "FAIL", &[]),
    ]);
    t.cache_config.stale_if_error = 10;

    t.request("GET", "/"); // warm cache

    clock::sleep(15); // now the entry is stale, but still within the grace period (10s max-age + 10s stale-if-error)

    t.request("GET", "/"); // hit backend error
    assert_eq!(200, t.status()); // stale-if-error saved the day
    assert_eq!(15, t.response().with(|r| r.get_age().unwrap()));

    clock::sleep(10); // now we're outside the grace period

    t.request("GET", "/"); // hit backend error
    assert_eq!(500, t.status()); // fail
}

#[rstest]
// All data sets assume that a 10s stale-if-error grace period has been configured
#[case::public_max_age_expired(&[("Cache-Control", "public, max-age=60")], Some(65))]
#[case::public_validateable_with_etag_no_ttl(
    &[("Cache-Control", "public"), ("ETag", "some-etag")],
    Some(5)
)]
#[case::public_validateable_with_last_modified_no_ttl(
    &[("Cache-Control", "public"), ("Last-Modified", "yesterday")],
    Some(5)
)]
#[case::public_s_maxage_will_be_served_stale_if_error_even_if_the_rfc_mandates_otherwise(
    &[("Cache-Control", "public, s-maxage=20")],
    Some(25)
)]
fn testResponsesThatMayBeUsedStaleIfError(
    #[case] response_headers: &[(&str, &str)],
    #[case] sleep_between_requests: Option<i64>,
) {
    let mut t = test();
    t.set_next_responses(vec![
        next(200, "OK", response_headers),
        next(500, "FAIL", &[]),
    ]);
    t.cache_config.stale_if_error = 10; // after stale, may be served for 10s

    t.request("GET", "/"); // warm cache

    if let Some(seconds) = sleep_between_requests {
        clock::sleep(seconds);
    }

    t.request("GET", "/"); // hit backend error

    assert_eq!(200, t.status());
    assert_eq!("OK", t.content());
    t.assert_trace_contains("stale-if-error");
}

#[rstest]
// All data sets assume that a 10s stale-if-error grace period has been configured
#[case::public_no_ttl_but_beyond_grace_period(&[("Cache-Control", "public")], Some(15))]
#[case::public_validateable_with_etag_no_ttl_but_beyond_grace_period(
    &[("Cache-Control", "public"), ("ETag", "some-etag")],
    Some(15)
)]
#[case::public_validateable_with_last_modified_no_ttl_but_beyond_grace_period(
    &[("Cache-Control", "public"), ("Last-Modified", "yesterday")],
    Some(15)
)]
#[case::public_stale_beyond_grace_period(&[("Cache-Control", "public, max-age=10")], Some(30))]
// Cache-control values that prohibit serving stale responses or responses without positive validation -
// see https://tools.ietf.org/html/rfc7234#section-4.2.4 and
// https://tools.ietf.org/html/rfc7234#section-5.2.2
#[case::no_cache_requires_positive_validation(
    &[("Cache-Control", "public, no-cache"), ("ETag", "some-etag")],
    None
)]
#[case::no_cache_requires_positive_validation_even_if_fresh(
    &[("Cache-Control", "public, no-cache, max-age=10")],
    None
)]
#[case::must_revalidate_requires_positive_validation_once_stale(
    &[("Cache-Control", "public, max-age=10, must-revalidate")],
    Some(15)
)]
#[case::proxy_revalidate_requires_positive_validation_once_stale(
    &[("Cache-Control", "public, max-age=10, proxy-revalidate")],
    Some(15)
)]
fn testResponsesThatMustNotBeUsedStaleIfError(
    #[case] response_headers: &[(&str, &str)],
    #[case] sleep_between_requests: Option<i64>,
) {
    let mut t = test();
    t.set_next_responses(vec![
        next(200, "OK", response_headers),
        next(500, "FAIL", &[]),
    ]);
    t.cache_config.stale_if_error = 10; // after stale, may be served for 10s
    // 'strict_smaxage' => true: an option upstream does not read

    t.request("GET", "/"); // warm cache

    if let Some(seconds) = sleep_between_requests {
        clock::sleep(seconds);
    }

    t.request("GET", "/"); // hit backend error

    assert_eq!(500, t.status());
}

#[test]
fn testSkipsConfiguredResponseHeadersForStore() {
    let mut t = test();
    let store_mock = Arc::new(StubStore {
        write: Some(Box::new(|_, response| {
            response.with(|r| {
                let headers = r.headers();
                assert!(!headers.has("Set-Cookie"));
                assert!(!headers.has("Another-One-To-Skip"));
                assert!(headers.has("Cache-Control"));
                assert!(headers.has("Another-One-To-Keep"));
            });
        })),
        ..StubStore::default()
    });

    t.set_next_response(
        200,
        &[
            ("Cache-Control", "public, s-maxage=20"),
            ("Set-Cookie", "foobar=value; path=/"),
            ("Another-One-To-Skip", "foobar"),
            ("Another-One-To-Keep", "foobar"),
        ],
        "Hello World",
    );

    let http_cache = HttpCache::new(
        t.kernel().clone(),
        store_mock.clone(),
        None,
        Options {
            skip_response_headers: ["Set-Cookie", "Another-One-To-Skip", "I-do-Not-Exist"]
                .map(PhpString::from)
                .to_vec(),
            ..Options::default()
        },
    );

    let response = http_cache
        .handle_request(&crate::http_cache::create("/"), MAIN_REQUEST, true)
        .unwrap();
    // $storeMock->expects($this->once())->method('write')
    assert_eq!(1, store_mock.writes.load(Ordering::SeqCst));

    let header = |name: &str| {
        response.with(|r| {
            r.headers()
                .get(name, None)
                .map(|v| v.to_string_lossy().into_owned())
        })
    };
    assert_eq!(
        Some("foobar=value; path=/"),
        header("Set-Cookie").as_deref()
    );
    assert_eq!(Some("foobar"), header("Another-One-To-Skip").as_deref());
    assert_eq!(Some("foobar"), header("Another-One-To-Keep").as_deref());
    assert!(!response.with(|r| r.headers().has("I-do-Not-Exist")));
}

#[test]
fn testStaleIfErrorWhenStrictSmaxageDisabled() {
    let mut t = test();
    t.set_next_responses(vec![
        next(200, "OK", &[("Cache-Control", "public, s-maxage=20")]),
        next(500, "FAIL", &[]),
    ]);
    t.cache_config.stale_if_error = 10;
    // 'strict_smaxage' => false: an option upstream does not read

    t.request("GET", "/"); // warm cache
    clock::sleep(25);
    t.request("GET", "/"); // hit backend error

    assert_eq!(200, t.status());
    assert_eq!("OK", t.content());
    t.assert_trace_contains("stale-if-error");
}

#[test]
fn testTraceHeaderNameCanBeChanged() {
    let mut t = test();
    t.cache_config.trace_header = PhpString::from("X-My-Header");
    t.set_default_response();
    t.request("GET", "/");

    assert!(t.has_header("X-My-Header"));
}

#[test]
fn testTraceLevelDefaultsToFullIfDebug() {
    let mut t = test();
    t.set_default_response();
    t.request("GET", "/");

    assert!(t.has_header("X-Symfony-Cache"));
    assert_eq!(Some("GET /: miss"), t.header("X-Symfony-Cache").as_deref());
}

#[test]
fn testTraceLevelDefaultsToNoneIfNotDebug() {
    let mut t = test();
    t.debug = Some(false);
    t.set_default_response();
    t.request("GET", "/");

    assert!(!t.has_header("X-Symfony-Cache"));
}

#[test]
fn testTraceLevelShort() {
    let mut t = test();
    t.cache_config.trace_level = Some(TraceLevel::Short);

    t.set_default_response();
    t.request("GET", "/");

    assert!(t.has_header("X-Symfony-Cache"));
    assert_eq!(Some("miss"), t.header("X-Symfony-Cache").as_deref());
}

impl Test {
    /// `new HttpCache($this->kernel, $this->store, null,
    /// $this->cacheConfig)` with `debug` set, as the QUERY tests build it.
    fn query_cache(&mut self) {
        self.store = Some(self.create_store());
        self.debug = Some(true);
        let mut options = self.cache_config.clone();
        options.debug = true;
        self.cache = Some(HttpCache::new(
            self.kernel().clone(),
            self.store.clone().unwrap(),
            None,
            options,
        ));
    }

    /// `$this->response = $this->cache->handle($request, MAIN_REQUEST,
    /// $this->catch)`.
    fn handle(&mut self, request: &RequestHandle) {
        let response = self
            .cache()
            .handle_request(request, MAIN_REQUEST, self.catch)
            .unwrap();
        self.response = Some(response);
    }
}

#[test]
fn testQueryMethodIsCacheable() {
    let mut t = test();
    t.customize(
        200,
        &[("Cache-Control", "public, max-age=10000")],
        "Query result",
        |request, _| {
            assert_eq!("QUERY", method_of(request));
        },
    );

    t.kernel().reset();
    t.query_cache();

    let request1 = create_query("/", "QUERY", "{\"query\": \"users\"}");
    t.handle(&request1);

    assert_eq!(200, t.status());
    t.assert_trace_contains("miss");
    assert_eq!("Query result", t.content());

    let request2 = create_query("/", "QUERY", "{\"query\": \"users\"}");
    t.handle(&request2);

    assert_eq!(200, t.status());
    assert!(t.has_header("Age"));
    assert_eq!("Query result", t.content());
}

#[test]
fn testQueryMethodDifferentBodiesCreateDifferentCacheEntries() {
    let mut t = test();
    t.set_next_responses(vec![
        next(
            200,
            "Users result",
            &[("Cache-Control", "public, max-age=10000")],
        ),
        next(
            200,
            "Posts result",
            &[("Cache-Control", "public, max-age=10000")],
        ),
    ]);

    t.query_cache();

    t.handle(&create_query("/", "QUERY", "{\"query\": \"users\"}"));

    assert_eq!("Users result", t.content());
    t.assert_trace_contains("miss");

    t.handle(&create_query("/", "QUERY", "{\"query\": \"posts\"}"));

    assert_eq!("Posts result", t.content());
    t.assert_trace_contains("miss");

    t.handle(&create_query("/", "QUERY", "{\"query\": \"users\"}"));

    assert_eq!("Users result", t.content());
    assert!(t.has_header("Age"));
}

#[test]
fn testQueryMethodWithEmptyBodyIsCacheable() {
    let mut t = test();
    t.set_next_response(
        200,
        &[("Cache-Control", "public, max-age=10000")],
        "Empty query result",
    );
    t.kernel().reset();
    t.query_cache();

    t.handle(&create_query("/", "QUERY", ""));

    assert_eq!(200, t.status());
    t.assert_trace_contains("miss");

    t.handle(&create_query("/", "QUERY", ""));

    assert_eq!(200, t.status());
    assert!(t.has_header("Age"));
}

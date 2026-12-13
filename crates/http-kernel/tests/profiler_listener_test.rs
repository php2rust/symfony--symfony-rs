//! Port of Symfony\Component\HttpKernel\Tests\EventListener\ProfilerListenerTest.php.
//! The mocked `Profiler` is a [`ProfilerListenerTarget`] that counts its
//! calls; `expects(...)` are asserted on the counts.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/ProfilerListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{Handle, PhpString, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::{ExceptionEvent, ResponseEvent, TerminateEvent};
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::profiler::{Profile, ProfileRef};
use symfony_http_kernel::profiler_listener::{ProfilerListener, ProfilerListenerTarget};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `$this->createMock(Profiler::class)`: `collect()` returns the
/// profile; the calls are counted.
struct MockProfiler {
    profile: ProfileRef,
    collect: AtomicUsize,
    enable: AtomicUsize,
    disable: AtomicUsize,
    calls: Mutex<Vec<&'static str>>,
}

impl MockProfiler {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            profile: Profile::new("token"),
            collect: AtomicUsize::new(0),
            enable: AtomicUsize::new(0),
            disable: AtomicUsize::new(0),
            calls: Mutex::new(Vec::new()),
        })
    }
}

impl ProfilerListenerTarget for MockProfiler {
    fn enable(&self) {
        self.enable.fetch_add(1, Ordering::SeqCst);
        self.calls.lock().unwrap().push("enable");
    }

    fn disable(&self) {
        self.disable.fetch_add(1, Ordering::SeqCst);
        self.calls.lock().unwrap().push("disable");
    }

    fn collect(
        &self,
        _request: &RequestHandle,
        _response: &mut Response,
        _exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        self.collect.fetch_add(1, Ordering::SeqCst);
        self.calls.lock().unwrap().push("collect");
        Ok(Some(self.profile.clone()))
    }

    /// Not configured: the mock returns `false`.
    fn save_profile(&self, _profile: &ProfileRef) -> Result<bool, Throwable> {
        self.calls.lock().unwrap().push("saveProfile");
        Ok(false)
    }
}

/// Test a main and sub request with an exception and `onlyException`
/// profiler option enabled.
#[test]
fn testKernelTerminate() {
    let profiler = MockProfiler::new();

    let main_request = Handle::new(Request::default());
    let sub_request = Handle::new(Request::default());
    let response = Handle::new(Response::default());

    let request_stack = RequestStack::default();
    request_stack.push(main_request.clone());

    let only_exception = true;
    let listener = ProfilerListener::new(
        profiler.clone(),
        request_stack,
        None,
        only_exception,
        false,
        None,
    );

    // main request
    listener
        .on_kernel_response(&ResponseEvent::new(
            Arc::new(StubKernel),
            main_request.clone(),
            MAIN_REQUEST,
            response.clone(),
            None,
        ))
        .unwrap();

    // sub request
    listener.on_kernel_exception(&ExceptionEvent::new(
        Arc::new(StubKernel),
        sub_request.clone(),
        SUB_REQUEST,
        HttpException::new(404, HttpArgs::default()).throwable(),
        false,
        None,
    ));
    listener
        .on_kernel_response(&ResponseEvent::new(
            Arc::new(StubKernel),
            sub_request,
            SUB_REQUEST,
            response.clone(),
            None,
        ))
        .unwrap();

    listener
        .on_kernel_terminate(&TerminateEvent::new(
            Arc::new(StubKernel),
            main_request,
            response,
        ))
        .unwrap();

    // $profiler->expects($this->once())->method('collect')
    assert_eq!(1, profiler.collect.load(Ordering::SeqCst));
}

/// `Request::create('/', 'GET', $parameters)`.
fn create(parameters: php_value::PhpArray) -> Request {
    Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("GET")),
            parameters,
            ..Create::default()
        },
    )
    .unwrap()
}

/// `collectRequestProvider()`: the request, and whether the profiler is
/// enabled (`Some(true)`), disabled or neither.
fn request_with_attribute() -> Request {
    let mut request = Request::create("/").unwrap();
    request.attributes_mut().set("profile", Value::Bool(true));
    request
}

#[rstest]
#[case::no_parameter(Request::create("/").unwrap(), None)]
#[case::query_one(create(php_array! { "profile" => "1" }), Some(true))]
#[case::query_zero(create(php_array! { "profile" => "0" }), Some(false))]
#[case::attribute(request_with_attribute(), Some(true))]
fn testCollectParameter(#[case] request: Request, #[case] enable: Option<bool>) {
    let profiler = MockProfiler::new();
    let request = Handle::new(request);
    let response = Handle::new(Response::default());

    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let listener = ProfilerListener::new(
        profiler.clone(),
        request_stack,
        None,
        false,
        false,
        Some("profile".to_owned()),
    );

    listener
        .on_kernel_response(&ResponseEvent::new(
            Arc::new(StubKernel),
            request,
            MAIN_REQUEST,
            response,
            None,
        ))
        .unwrap();

    // collect once; enable() or disable() once as `$enable` says, never
    // for null
    let expected = match enable {
        None => (1, 0, 0),
        Some(true) => (1, 1, 0),
        Some(false) => (1, 0, 1),
    };
    assert_eq!(
        expected,
        (
            profiler.collect.load(Ordering::SeqCst),
            profiler.enable.load(Ordering::SeqCst),
            profiler.disable.load(Ordering::SeqCst),
        )
    );
}

//! Port of Symfony\Component\HttpKernel\Tests\EventListener\ProfilerListenerTest.php.
//! The mocked `Profiler` is a [`ProfilerListenerTarget`] that counts its
//! calls; `expects(...)` are asserted on the counts.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/ProfilerListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{Handle, PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::argument_resolver::ArgumentResolver;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::controller_resolver::{ClassRegistry, ClosureObject, ControllerResolver};
use symfony_http_kernel::data_collector::ExceptionDataCollector;
use symfony_http_kernel::error_listener::ErrorListener;
use symfony_http_kernel::event::{ExceptionEvent, ResponseEvent, TerminateEvent};
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, Options, TerminableInterface as _,
};
use symfony_http_kernel::profiler::{
    Find, Profile, ProfileRef, Profiler, ProfilerStorageInterface, collector,
};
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
        _response: &ResponseHandle,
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

/// The stub of `ProfilerStorageInterface`: `write()` keeps the profile.
#[derive(Default)]
struct MemoryStorage(Mutex<Vec<ProfileRef>>);

impl ProfilerStorageInterface for MemoryStorage {
    fn class(&self) -> &'static str {
        "ProfilerStorageInterface"
    }

    fn find(&self, _: &Find<'_>) -> Result<Vec<PhpArray>, Throwable> {
        Ok(Vec::new())
    }

    fn read(&self, _: &str) -> Result<Option<ProfileRef>, Throwable> {
        Ok(None)
    }

    fn write(&self, profile: &ProfileRef) -> Result<bool, Throwable> {
        self.0.lock().unwrap().push(profile.clone());
        Ok(true)
    }

    fn purge(&self) {}
}

#[test]
fn testMainRequestExceptionIsKeptWhenTheErrorPageIsRenderedBySubRequest() {
    let storage = Arc::new(MemoryStorage::default());
    let mut profiler = Profiler::new(storage.clone(), None, true);
    profiler.add(collector::collector(
        Box::new(ExceptionDataCollector::new()),
    ));

    let request_stack = RequestStack::default();
    let dispatcher = Arc::new(EventDispatcher::new());
    let error_page = ClosureObject::anonymous(
        Controller::new(|_| {
            Ok(ControllerResult::Response(Handle::new(
                Response::new(Some("error page"), 500, ResponseHeaderBag::empty()).unwrap(),
            )))
        }),
        Vec::<String>::new(),
    );
    dispatcher
        .add_subscriber(Arc::new(ErrorListener::new(
            Value::new_object(error_page),
            None,
            false,
            Vec::new(),
            Vec::new(),
        )))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(ProfilerListener::new(
            Arc::new(Mutex::new(profiler)),
            request_stack.clone(),
            None,
            false,
            false,
            None,
        )))
        .unwrap();
    let kernel = HttpKernel::new(
        dispatcher,
        Arc::new(ControllerResolver::new(
            Arc::new(ClassRegistry::new()),
            None,
        )),
        Options {
            request_stack: Some(request_stack),
            argument_resolver: Arc::new(ArgumentResolver::default()),
            handle_all_throwables: false,
        },
    );

    let failing = ClosureObject::anonymous(
        Controller::new(|_| {
            Err(PhpException::new(PhpClass::RuntimeException, "main request failed").throwable())
        }),
        Vec::<String>::new(),
    );
    let mut request = Request::create("/").unwrap();
    request
        .attributes_mut()
        .set("_controller", Value::new_object(failing));
    let request = Handle::new(request);

    let response = kernel.handle(&request, MAIN_REQUEST, true).unwrap();
    kernel.terminate(&request, &response).unwrap();

    let token = response
        .with(|r| r.headers().get("X-Debug-Token", None))
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let main_profile = storage
        .0
        .lock()
        .unwrap()
        .iter()
        .find(|p| p.get_token() == token)
        .cloned()
        .unwrap();
    assert_eq!(1, main_profile.get_children().len());

    let exception_collector = main_profile.get_collector("exception").unwrap();
    let guard = exception_collector.lock().unwrap();
    let exception_collector = guard
        .as_any()
        .downcast_ref::<ExceptionDataCollector>()
        .unwrap();
    assert!(exception_collector.has_exception());
    assert_eq!(
        Some(PhpString::from("main request failed")),
        exception_collector.get_message()
    );
}

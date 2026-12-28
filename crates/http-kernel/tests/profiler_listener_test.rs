//! Port of Symfony\Component\HttpKernel\Tests\EventListener\ProfilerListenerTest.php.
//! The mocked `Profiler` is a [`ProfilerListenerTarget`] that counts its
//! calls; `expects(...)` are asserted on the counts.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/ProfilerListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_kernel::argument_resolver::ArgumentResolver;
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use php2rs_rustfony_http_kernel::controller_resolver::{
    ClassRegistry, ClosureObject, ControllerResolver,
};
use php2rs_rustfony_http_kernel::data_collector::ExceptionDataCollector;
use php2rs_rustfony_http_kernel::error_listener::ErrorListener;
use php2rs_rustfony_http_kernel::event::{ExceptionEvent, ResponseEvent, TerminateEvent};
use php2rs_rustfony_http_kernel::exception::{
    HttpArgs, HttpException, PhpClass, PhpException, Throwable, class_of, message_of,
};
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, Options, TerminableInterface as _,
};
use php2rs_rustfony_http_kernel::profiler::{
    Find, Profile, ProfileRef, Profiler, ProfilerStorageInterface, collector,
};
use php2rs_rustfony_http_kernel::profiler_listener::{ProfilerListener, ProfilerListenerTarget};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;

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
    /// The path info of each collected request, and whether there was an
    /// exception.
    collected: Mutex<Vec<(String, bool)>>,
    saved: Mutex<Vec<ProfileRef>>,
}

impl MockProfiler {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            profile: Profile::new("token"),
            collect: AtomicUsize::new(0),
            enable: AtomicUsize::new(0),
            disable: AtomicUsize::new(0),
            calls: Mutex::new(Vec::new()),
            collected: Mutex::new(Vec::new()),
            saved: Mutex::new(Vec::new()),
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
        request: &RequestHandle,
        _response: &ResponseHandle,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        let path_info = request.with_mut(Request::get_path_info).unwrap();
        self.collected.lock().unwrap().push((
            path_info.to_string_lossy().into_owned(),
            exception.is_some(),
        ));
        self.collect.fetch_add(1, Ordering::SeqCst);
        self.calls.lock().unwrap().push("collect");
        Ok(Some(self.profile.clone()))
    }

    /// Not configured: the mock returns `false`.
    fn save_profile(&self, profile: &ProfileRef) -> Result<bool, Throwable> {
        self.saved.lock().unwrap().push(profile.clone());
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
fn create(parameters: php2rs_compatibility_tools::value::PhpArray) -> Request {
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

const DEV_TOOLS: &str = "/.well-known/appspecific/com.chrome.devtools.json";

/// `$excludedHttpCodes`.
type HttpCodes = &'static [(i64, &'static [&'static str])];

/// `new ProfilerListener($profiler, $requestStack, null, false, false,
/// $collectParameter, $excludedPaths, $excludedHttpCodes)`.
fn excluding(
    profiler: &Arc<MockProfiler>,
    request_stack: &RequestStack,
    collect_parameter: Option<&str>,
    excluded_paths: &[&str],
    excluded_http_codes: HttpCodes,
) -> Result<ProfilerListener, Throwable> {
    let patterns = |paths: &[&str]| -> Vec<PhpString> {
        paths.iter().map(|path| PhpString::from(*path)).collect()
    };
    let codes: Vec<(i64, Vec<PhpString>)> = excluded_http_codes
        .iter()
        .map(|(code, paths)| (*code, patterns(paths)))
        .collect();
    ProfilerListener::new(
        profiler.clone(),
        request_stack.clone(),
        None,
        false,
        false,
        collect_parameter.map(str::to_owned),
    )
    .with_exclusions(&patterns(excluded_paths), &codes)
}

fn request(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

fn response(status_code: i64) -> ResponseHandle {
    Handle::new(Response::new(Some(""), status_code, ResponseHeaderBag::empty()).unwrap())
}

fn respond(
    listener: &ProfilerListener,
    request: &RequestHandle,
    request_type: i64,
    response: &ResponseHandle,
) {
    listener
        .on_kernel_response(&ResponseEvent::new(
            Arc::new(StubKernel),
            request.clone(),
            request_type,
            response.clone(),
            None,
        ))
        .unwrap();
}

fn terminate(listener: &ProfilerListener, request: &RequestHandle, response: &ResponseHandle) {
    listener
        .on_kernel_terminate(&TerminateEvent::new(
            Arc::new(StubKernel),
            request.clone(),
            response.clone(),
        ))
        .unwrap();
}

/// `assertProfileCollected($expected, $request, $response, $excludedPaths,
/// $excludedHttpCodes)`.
fn assert_profile_collected(
    expected: bool,
    path_info: &str,
    status_code: i64,
    excluded_paths: &[&str],
    excluded_http_codes: HttpCodes,
) {
    let profiler = MockProfiler::new();
    let request = request(path_info);
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let listener = excluding(
        &profiler,
        &request_stack,
        None,
        excluded_paths,
        excluded_http_codes,
    )
    .unwrap();
    respond(&listener, &request, MAIN_REQUEST, &response(status_code));

    assert_eq!(
        usize::from(expected),
        profiler.collect.load(Ordering::SeqCst)
    );
}

#[rstest]
#[case::no_exclusion_configured("/", &[], true)]
#[case::the_chrome_dev_tools_probe(DEV_TOOLS, &[r"^/\.well-known/"], false)]
#[case::non_matching_path("/api/foo", &[r"^/\.well-known/"], true)]
#[case::patterns_are_case_sensitive("/.WELL-KNOWN/x", &[r"^/\.well-known/"], true)]
#[case::patterns_are_alternated("/bar", &["^/foo", "^/bar"], false)]
#[case::patterns_are_not_anchored("/a/.well-known/b", &[r"\.well-known"], false)]
#[case::the_path_info_is_url_decoded("/étape", &["^/étape"], false)]
fn testExcludedPaths(
    #[case] path_info: &str,
    #[case] excluded_paths: &[&str],
    #[case] collected: bool,
) {
    assert_profile_collected(collected, path_info, 200, excluded_paths, &[]);
}

#[rstest]
#[case::no_exclusion_configured(200, "/", &[], true)]
#[case::matching_code(404, "/", &[(404, &[] as &[&str])], false)]
#[case::non_matching_code(200, "/", &[(404, &[] as &[&str])], true)]
#[case::other_error_code(500, "/", &[(404, &[] as &[&str])], true)]
#[case::matching_code_non_matching_path(404, "/foo", &[(404, &["^/bar"] as &[&str])], true)]
#[case::matching_code_and_path(404, "/bar", &[(404, &["^/bar"] as &[&str])], false)]
#[case::paths_are_case_sensitive(404, "/FOO", &[(404, &["^/foo"] as &[&str])], true)]
#[case::the_second_code_matches(400, "/foo", &[(404, &[] as &[&str]), (400, &["^/foo"])], false)]
fn testExcludedHttpCodes(
    #[case] status_code: i64,
    #[case] path_info: &str,
    #[case] excluded_http_codes: HttpCodes,
    #[case] collected: bool,
) {
    assert_profile_collected(collected, path_info, status_code, &[], excluded_http_codes);
}

#[rstest]
#[case::by_path(&[r"^/\.well-known/"], &[])]
#[case::by_http_status_code(&[], &[(404, &[] as &[&str])])]
fn testExcludedRequestDoesNotLeakItsExceptionToTheNextRequest(
    #[case] excluded_paths: &[&str],
    #[case] excluded_http_codes: HttpCodes,
) {
    let profiler = MockProfiler::new();
    let excluded = request(DEV_TOOLS);
    let next = request("/");

    let request_stack = RequestStack::default();
    request_stack.push(excluded.clone());

    let listener = excluding(
        &profiler,
        &request_stack,
        None,
        excluded_paths,
        excluded_http_codes,
    )
    .unwrap();

    listener.on_kernel_exception(&ExceptionEvent::new(
        Arc::new(StubKernel),
        excluded.clone(),
        MAIN_REQUEST,
        HttpException::new(404, HttpArgs::default()).throwable(),
        false,
        None,
    ));
    respond(&listener, &excluded, MAIN_REQUEST, &response(404));

    request_stack.pop();
    request_stack.push(next.clone());
    respond(&listener, &next, MAIN_REQUEST, &response(200));

    assert_eq!(
        vec![("/".to_owned(), false)],
        *profiler.collected.lock().unwrap()
    );
}

#[rstest]
#[case::the_parameter_cannot_enable_collection("1")]
#[case::the_parameter_cannot_disable_the_profiler_for_the_next_requests("0")]
fn testExcludedRequestIsNotForcedByTheCollectParameter(#[case] collect_parameter_value: &str) {
    let profiler = MockProfiler::new();
    let request = Handle::new(
        Request::create_with(
            DEV_TOOLS,
            Create {
                method: Some(PhpString::from("GET")),
                parameters: php_array! { "profile" => collect_parameter_value },
                ..Create::default()
            },
        )
        .unwrap(),
    );

    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let listener = excluding(
        &profiler,
        &request_stack,
        Some("profile"),
        &[r"^/\.well-known/"],
        &[],
    )
    .unwrap();
    respond(&listener, &request, MAIN_REQUEST, &response(200));

    // never collect(), enable() or disable()
    assert_eq!(Vec::<&str>::new(), *profiler.calls.lock().unwrap());
}

#[test]
fn testSubRequestsAreExcludedOnTheirOwnPathInfo() {
    let profiler = MockProfiler::new();
    let response = response(200);
    let main_request = request("/");
    let sub_request = request(DEV_TOOLS);

    let request_stack = RequestStack::default();
    request_stack.push(main_request.clone());
    let listener = excluding(&profiler, &request_stack, None, &[r"^/\.well-known/"], &[]).unwrap();

    request_stack.push(sub_request.clone());
    respond(&listener, &sub_request, SUB_REQUEST, &response);
    request_stack.pop();

    respond(&listener, &main_request, MAIN_REQUEST, &response);
    terminate(&listener, &main_request, &response);

    assert_eq!(
        vec![("/".to_owned(), false)],
        *profiler.collected.lock().unwrap()
    );
}

#[test]
fn testExcludingTheMainRequestKeepsTheProfilesOfItsSubRequests() {
    let profiler = MockProfiler::new();
    let response = response(200);
    let main_request = request(DEV_TOOLS);
    let sub_request = request("/inner");

    let request_stack = RequestStack::default();
    request_stack.push(main_request.clone());
    let listener = excluding(&profiler, &request_stack, None, &[r"^/\.well-known/"], &[]).unwrap();

    request_stack.push(sub_request.clone());
    respond(&listener, &sub_request, SUB_REQUEST, &response);
    request_stack.pop();

    respond(&listener, &main_request, MAIN_REQUEST, &response);
    terminate(&listener, &main_request, &response);

    assert_eq!(
        vec![("/inner".to_owned(), false)],
        *profiler.collected.lock().unwrap()
    );
    let saved = profiler.saved.lock().unwrap();
    assert_eq!(1, saved.len());
    assert!(Arc::ptr_eq(&profiler.profile, &saved[0]));
}

/// The message of the `\LogicException` for the pattern `^/foo(`.
fn invalid_pattern(excluded_paths: &[&str], excluded_http_codes: HttpCodes) -> String {
    let Err(e) = excluding(
        &MockProfiler::new(),
        &RequestStack::default(),
        None,
        excluded_paths,
        excluded_http_codes,
    ) else {
        panic!("a LogicException");
    };
    assert_eq!("LogicException", class_of(&*e));
    message_of(&*e).to_string_lossy().into_owned()
}

#[test]
fn testExcludedPathsRejectInvalidRegularExpressions() {
    assert_eq!(
        format!(
            "Invalid regular expression in the \"$excludedPaths\" argument of \"{}\": \"^/foo(\".",
            php2rs_rustfony_http_kernel::profiler_listener::CLASS
        ),
        invalid_pattern(&["^/foo("], &[])
    );
}

#[test]
fn testExcludedHttpCodesRejectInvalidRegularExpressions() {
    assert_eq!(
        format!(
            "Invalid regular expression in the \"$excludedHttpCodes\" argument of \"{}\": \"^/foo(\".",
            php2rs_rustfony_http_kernel::profiler_listener::CLASS
        ),
        invalid_pattern(&[], &[(404, &["^/foo("] as &[&str])])
    );
}

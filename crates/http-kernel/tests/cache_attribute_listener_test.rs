//! Port of Symfony\Component\HttpKernel\Tests\EventListener\CacheAttributeListenerTest.php.
//!
//! `TestEntity` and `TestController` (declared in the test file) are PHP
//! objects with the methods and properties the expressions read;
//! `CacheAttributeController` is a controller with the attributes PHP
//! reflection gives each action (the class's, then the method's). The
//! `time-sensitive` group's clock mock is used where a test sets the time.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/CacheAttributeListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::datetime::{self, DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value,
};
use php2rs_rustfony_http_kernel::argument_resolver::ArgumentResolver;
use php2rs_rustfony_http_kernel::cache_attribute::{self, Cache, Dynamic};
use php2rs_rustfony_http_kernel::cache_attribute_listener::CacheAttributeListener;
use php2rs_rustfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, ResponseHandle,
};
use php2rs_rustfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use php2rs_rustfony_http_kernel::controller_resolver::{
    ClassRegistry, ClosureObject, ControllerResolver,
};
use php2rs_rustfony_http_kernel::event::{ControllerArgumentsEvent, ExceptionEvent, ResponseEvent};
use php2rs_rustfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, KernelEvents, KernelRef, Options,
};
use php2rs_rustfony_http_kernel::is_signature_valid_attribute_listener::{
    IsSignatureValid, IsSignatureValidAttributeListener,
};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uri_signer::UriSigner;

use crate::event_fixtures::{BAZ, baz};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

const TEST_ENTITY: &str = "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\TestEntity";
const TEST_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\TestController";
const CACHE_ATTRIBUTE_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\CacheAttributeController";

/// `CacheAttributeController::CLASS_SMAXAGE`.
const CLASS_SMAXAGE: i64 = 20;
/// `CacheAttributeController::METHOD_SMAXAGE`.
const METHOD_SMAXAGE: i64 = 25;

/// `Fri, 23 Aug 2013 00:00:00 GMT`.
const AUG_23_2013: i64 = 1_377_216_000;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `getKernel()`.
fn get_kernel() -> KernelRef {
    Arc::new(StubKernel)
}

/// `new \DateTimeImmutable('Fri, 23 Aug 2013 00:00:00 GMT')`.
fn aug_23_2013() -> Value {
    DateTimeImmutable::from_timestamp(AUG_23_2013, 0, TimeZone::Gmt).object()
}

/// `TestEntity`.
#[derive(Debug)]
struct TestEntity;

impl PhpObject for TestEntity {
    fn class(&self) -> &str {
        TEST_ENTITY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getDate".to_owned(), "getId".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getdate" => Some(Ok(aug_23_2013())),
            "getid" => Some(Ok(Value::from("12345"))),
            _ => None,
        }
    }
}

/// `new TestEntity()`.
fn entity() -> Value {
    Value::new_object(TestEntity)
}

/// `TestController`, with its public `$cache`.
#[derive(Debug)]
struct TestController {
    cache: bool,
}

impl PhpObject for TestController {
    fn class(&self) -> &str {
        TEST_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("cache", Value::Bool(self.cache));
        properties
    }
}

/// `CacheAttributeController`.
#[derive(Debug)]
struct CacheAttributeController;

impl PhpObject for CacheAttributeController {
    fn class(&self) -> &str {
        CACHE_ATTRIBUTE_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `static fn (TestEntity $test) => new Response()`.
fn entity_closure() -> Controller {
    Controller::new(|_| Ok(ControllerResult::Response(Handle::new(Response::default()))))
        .with_parameters([Parameter::new("test").typed(TEST_ENTITY)])
}

/// `[new CacheAttributeController(), $method]`.
fn cache_attribute_controller(method: &str) -> Controller {
    let class_attribute = Cache {
        smaxage: Some(CLASS_SMAXAGE.into()),
        ..Cache::default()
    };
    let mut attributes = vec![class_attribute.value()];
    if method == "foo" {
        attributes.push(
            Cache {
                smaxage: Some(METHOD_SMAXAGE.into()),
                ..Cache::default()
            }
            .value(),
        );
    }
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!("{CACHE_ATTRIBUTE_CONTROLLER}::{method}"))
        .with_callable(Value::Array(PhpArray::list([
            Value::new_object(CacheAttributeController),
            Value::from(method),
        ])))
        .with_attributes(attributes)
}

/// `[new TestController($cache), '__invoke']`.
fn test_controller(cache: bool) -> Controller {
    entity_closure()
        .with_name(format!("{TEST_CONTROLLER}::__invoke"))
        .with_callable(Value::Array(PhpArray::list([
            Value::new_object(TestController { cache }),
            Value::from("__invoke"),
        ])))
}

/// `createRequest(...$cache)`: `new Request([], [], ['_cache' => $cache])`.
fn create_request(caches: Vec<Cache>) -> RequestHandle {
    let mut request = Request::default();
    request.attributes_mut().set(
        "_cache",
        Value::Array(PhpArray::list(caches.into_iter().map(Cache::value))),
    );
    Handle::new(request)
}

/// `createEventMock($request, $response)`.
fn create_event_mock(request: &RequestHandle, response: &ResponseHandle) -> ResponseEvent {
    ResponseEvent::new(
        get_kernel(),
        request.clone(),
        MAIN_REQUEST,
        response.clone(),
        None,
    )
}

/// `setUp()`'s listener, response, request and event.
struct Fixture {
    listener: CacheAttributeListener,
    response: ResponseHandle,
    request: RequestHandle,
    event: ResponseEvent,
}

impl Fixture {
    fn new() -> Self {
        let response = Handle::new(Response::default());
        let request = create_request(vec![Cache::default()]);
        let event = create_event_mock(&request, &response);
        Self {
            listener: CacheAttributeListener::new(),
            response,
            request,
            event,
        }
    }

    /// `$this->request->attributes->set('_cache', [$cache])`.
    fn set_cache(&self, cache: Cache) {
        self.request.with_mut(|r| {
            r.attributes_mut()
                .set("_cache", Value::Array(PhpArray::list([cache.value()])));
        });
    }
}

/// `tearDown()`: the default time zone comes back.
struct DefaultTimezone(String);

impl DefaultTimezone {
    fn save() -> Self {
        Self(datetime::date_default_timezone_get().name())
    }
}

impl Drop for DefaultTimezone {
    fn drop(&mut self) {
        datetime::date_default_timezone_set(&self.0);
    }
}

fn has_directive(response: &ResponseHandle, key: &str) -> bool {
    response.with(|r| r.headers().has_cache_control_directive(key))
}

fn directive(response: &ResponseHandle, key: &str) -> Value {
    response.with(|r| r.headers().get_cache_control_directive(key))
}

fn max_age(response: &ResponseHandle) -> Option<i64> {
    response.with(|r| r.get_max_age().unwrap())
}

fn header(response: &ResponseHandle, name: &str) -> Option<String> {
    response.with(|r| {
        r.headers()
            .get(name, None)
            .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
    })
}

fn vary(response: &ResponseHandle) -> Vec<String> {
    response.with(|r| {
        r.get_vary()
            .iter()
            .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
            .collect()
    })
}

fn status(result: ControllerResult) -> i64 {
    match result {
        ControllerResult::Response(response) => response.with(Response::get_status_code),
        ControllerResult::Value(value) => panic!("a response, got {value:?}"),
    }
}

/// `hash('sha256', '12345')`.
const SHA256_12345: &str = "5994471abb01112afcc18159f6cc74b4f511b99806da59b3caf5a9c173cacfc5";

fn set_attribute(request: &RequestHandle, key: &str, value: Value) {
    request.with_mut(|r| r.attributes_mut().set(key, value));
}

fn set_header(request: &RequestHandle, key: &str, value: &str) {
    request.with_mut(|r| r.headers_mut().set(key.as_bytes(), value, true).unwrap());
}

#[test]
fn testWontReassignResponseWhenResponseIsUnsuccessful() {
    let f = Fixture::new();
    let response = f.event.get_response().clone();

    f.response
        .with_mut(|r| r.set_status_code(500, None).map(|_| ()))
        .unwrap();

    f.listener.on_kernel_response(&f.event).unwrap();

    assert!(response.same(f.event.get_response()));
}

/// `new Response('', $statusCode)`.
fn response_with_status(status_code: i64) -> Response {
    let mut response = Response::default();
    response.set_status_code(status_code, None).unwrap();
    response
}

fn public_3600() -> Cache {
    Cache {
        public: Some(true),
        maxage: Some(3600.into()),
        ..Cache::default()
    }
}

#[rstest]
#[case::moved_permanently(301)]
#[case::permanent_redirect(308)]
fn testCacheAttributeIsAppliedToPermanentRedirect(#[case] status_code: i64) {
    let request = create_request(vec![public_3600()]);
    let response = Handle::new(response_with_status(status_code));

    CacheAttributeListener::new()
        .on_kernel_response(&create_event_mock(&request, &response))
        .unwrap();

    assert!(has_directive(&response, "public"));
    assert_eq!(Value::from("3600"), directive(&response, "max-age"));
}

#[rstest]
#[case::moved_permanently(|| response_with_status(301))]
#[case::permanent_redirect(|| response_with_status(308))]
fn testCacheAttributeEventIsAppliedToPermanentRedirect(#[case] response: fn() -> Response) {
    let response = handle_with(
        EventDispatcher::new(),
        &Handle::new(Request::default()),
        vec![public_3600().value()],
        response,
    );

    assert!(has_directive(&response, "public"));
    assert_eq!(Value::from("3600"), directive(&response, "max-age"));
}

#[test]
fn testWontReassignResponseWhenNoConfigurationIsPresent() {
    let f = Fixture::new();
    let response = f.event.get_response().clone();

    f.request.with_mut(|r| r.attributes_mut().remove("_cache"));

    f.listener.on_kernel_response(&f.event).unwrap();

    assert!(response.same(f.event.get_response()));
}

/// `$this->listener->onKernelResponse($this->createEventMock($request,
/// $this->response))` for a request with `cache`.
fn respond(cache: Cache) -> ResponseHandle {
    let f = Fixture::new();
    let request = create_request(vec![cache]);
    f.listener
        .on_kernel_response(&create_event_mock(&request, &f.response))
        .unwrap();
    f.response
}

#[test]
fn testResponseIsPublicIfSharedMaxAgeSetAndPublicNotOverridden() {
    let response = respond(Cache {
        smaxage: Some(1.into()),
        ..Cache::default()
    });

    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
}

#[test]
fn testResponseIsPublicIfConfigurationIsPublicTrue() {
    let response = respond(Cache {
        public: Some(true),
        ..Cache::default()
    });

    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
}

#[test]
fn testResponseIsPrivateIfConfigurationIsPublicFalse() {
    let response = respond(Cache {
        public: Some(false),
        ..Cache::default()
    });

    assert!(!has_directive(&response, "public"));
    assert!(has_directive(&response, "private"));
}

#[test]
fn testResponseIsPublicIfConfigurationIsPublicTrueNoStoreFalse() {
    let response = respond(Cache {
        public: Some(true),
        no_store: Some(false),
        ..Cache::default()
    });

    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
    assert!(!has_directive(&response, "no-store"));
}

#[test]
fn testResponseKeepPublicIfConfigurationIsPublicTrueNoStoreTrue() {
    let response = respond(Cache {
        public: Some(true),
        no_store: Some(true),
        ..Cache::default()
    });

    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
    assert!(has_directive(&response, "no-store"));
}

#[test]
fn testResponseKeepPrivateNoStoreIfConfigurationIsNoStoreTrue() {
    let response = respond(Cache {
        no_store: Some(true),
        ..Cache::default()
    });

    assert!(!has_directive(&response, "public"));
    assert!(has_directive(&response, "private"));
    assert!(has_directive(&response, "no-store"));
}

#[test]
fn testResponseIsPublicIfSharedMaxAgeSetAndNoStoreIsTrue() {
    let response = respond(Cache {
        smaxage: Some(1.into()),
        no_store: Some(true),
        ..Cache::default()
    });

    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
    assert!(has_directive(&response, "no-store"));
}

#[test]
fn testResponseVary() {
    let vary_headers = vec!["foobar".to_owned()];
    let response = respond(Cache {
        vary: vary_headers.clone(),
        ..Cache::default()
    });

    assert!(response.with(Response::has_vary));
    assert_eq!(vary(&response), vary_headers);
}

#[test]
fn testResponseVaryWhenVaryNotSet() {
    let f = Fixture::new();
    let request = create_request(vec![Cache::default()]);
    f.response
        .with_mut(|r| r.set_vary(vec!["foobar"], true).map(|_| ()))
        .unwrap();

    f.listener
        .on_kernel_response(&create_event_mock(&request, &f.response))
        .unwrap();
    assert!(f.response.with(Response::has_vary));
    let result = vary(&f.response);
    assert!(
        !result.is_empty(),
        "Existing vary headers should not be removed"
    );
    assert_eq!(result, ["foobar"], "Vary header should not be changed");
}

#[test]
fn testResponseIsPrivateIfConfigurationIsPublicNotSet() {
    let response = respond(Cache::default());

    assert!(!has_directive(&response, "public"));
}

#[test]
fn testAttributeConfigurationsAreSetOnResponse() {
    let f = Fixture::new();
    assert_eq!(max_age(&f.response), None);
    assert!(f.response.with(|r| r.get_expires().unwrap()).is_none());
    assert!(!has_directive(&f.response, "s-maxage"));
    assert!(!has_directive(&f.response, "max-stale"));
    assert!(!has_directive(&f.response, "stale-while-revalidate"));
    assert!(!has_directive(&f.response, "stale-if-error"));
    assert!(!has_directive(&f.response, "no-store"));

    f.set_cache(Cache {
        expires: Some("tomorrow".to_owned()),
        maxage: Some("15".into()),
        smaxage: Some("15".into()),
        max_stale: Some("5".into()),
        stale_while_revalidate: Some("6".into()),
        stale_if_error: Some("7".into()),
        no_store: Some(true),
        ..Cache::default()
    });

    f.listener.on_kernel_response(&f.event).unwrap();

    assert_eq!(max_age(&f.response), Some(15));
    assert_eq!(directive(&f.response, "s-maxage"), Value::from("15"));
    assert_eq!(directive(&f.response, "max-stale"), Value::from("5"));
    assert_eq!(
        directive(&f.response, "stale-while-revalidate"),
        Value::from("6")
    );
    assert_eq!(directive(&f.response, "stale-if-error"), Value::from("7"));
    assert!(has_directive(&f.response, "no-store"));
    assert!(f.response.with(|r| r.get_expires().unwrap()).is_some());
}

/// `maxage`, `smaxage`, `maxStale`, `staleWhileRevalidate` and
/// `staleIfError` all `'1 day'`.
fn one_day() -> Cache {
    Cache {
        maxage: Some("1 day".into()),
        smaxage: Some("1 day".into()),
        max_stale: Some("1 day".into()),
        stale_while_revalidate: Some("1 day".into()),
        stale_if_error: Some("1 day".into()),
        ..Cache::default()
    }
}

#[test]
fn testCacheMaxAgeSupportsStrtotimeFormat() {
    let f = Fixture::new();
    f.set_cache(one_day());

    f.listener.on_kernel_response(&f.event).unwrap();

    assert_eq!(directive(&f.response, "s-maxage"), Value::from("86400"));
    assert_eq!(max_age(&f.response), Some(86400));
    assert_eq!(directive(&f.response, "max-stale"), Value::from("86400"));
    assert_eq!(
        directive(&f.response, "stale-if-error"),
        Value::from("86400")
    );
}

#[test]
fn testCacheMaxAgeIgnoresDaylightSavingTime() {
    let _timezone = DefaultTimezone::save();
    let f = Fixture::new();
    datetime::date_default_timezone_set("America/Los_Angeles");
    // `2025-11-01 12:00:00` in America/Los_Angeles (PDT).
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_762_023_600);

    f.set_cache(one_day());

    f.listener.on_kernel_response(&f.event).unwrap();

    assert_eq!(max_age(&f.response), Some(86400));
    assert_eq!(directive(&f.response, "s-maxage"), Value::from("86400"));
    assert_eq!(directive(&f.response, "max-stale"), Value::from("86400"));
    assert_eq!(
        directive(&f.response, "stale-while-revalidate"),
        Value::from("86400")
    );
    assert_eq!(
        directive(&f.response, "stale-if-error"),
        Value::from("86400")
    );
}

/// A `ControllerArgumentsEvent` for `static fn (TestEntity $test) => new
/// Response()` given `$entity`.
fn controller_arguments_event(
    request: &RequestHandle,
    controller: Controller,
) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(
        get_kernel(),
        controller,
        vec![entity()],
        request.clone(),
        None,
    )
}

/// Runs the controller of `event` with the entity, then `onKernelResponse`
/// on its response.
fn run_controller(
    listener: &CacheAttributeListener,
    request: &RequestHandle,
    event: &ControllerArgumentsEvent,
) -> ResponseHandle {
    let ControllerResult::Response(controller_response) =
        event.get_controller().call(&[entity()]).unwrap()
    else {
        panic!("a response");
    };
    let response_event = ResponseEvent::new(
        get_kernel(),
        request.clone(),
        MAIN_REQUEST,
        controller_response,
        None,
    );
    listener.on_kernel_response(&response_event).unwrap();

    response_event.get_response().clone()
}

#[rstest]
#[case::method("test.getDate()")]
#[case::variable("date")]
#[case::argument("args[\"test\"].getDate()")]
#[case::request_attribute("request.attributes.get(\"date\")")]
fn testLastModifiedNotModifiedResponse(#[case] expression: &str) {
    let request = create_request(vec![Cache {
        last_modified: Some(expression.into()),
        ..Cache::default()
    }]);
    set_attribute(&request, "date", aug_23_2013());
    set_header(
        &request,
        "If-Modified-Since",
        "Fri, 23 Aug 2013 00:00:00 GMT",
    );

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, entity_closure());

    listener.on_kernel_controller_arguments(&event).unwrap();
    let response = event.get_controller().call(&[entity()]).unwrap();

    assert_eq!(status(response), 304);
}

#[rstest]
#[case::method("test.getDate()")]
#[case::variable("date")]
#[case::argument("args[\"test\"].getDate()")]
#[case::request_attribute("request.attributes.get(\"date\")")]
fn testLastModifiedHeader(#[case] expression: &str) {
    let request = create_request(vec![Cache {
        last_modified: Some(expression.into()),
        ..Cache::default()
    }]);
    set_attribute(&request, "date", aug_23_2013());

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, entity_closure());
    listener.on_kernel_controller_arguments(&event).unwrap();

    let response = run_controller(&listener, &request, &event);

    assert_eq!(response.with(Response::get_status_code), 200);
    assert!(response.with(|r| r.headers().has("Last-Modified")));
    assert_eq!(
        header(&response, "Last-Modified").as_deref(),
        Some("Fri, 23 Aug 2013 00:00:00 GMT")
    );
}

#[rstest]
#[case::method("test.getId()")]
#[case::variable("id")]
#[case::argument("args[\"test\"].getId()")]
#[case::request_attribute("request.attributes.get(\"id\")")]
fn testEtagNotModifiedResponse(#[case] expression: &str) {
    let request = create_request(vec![Cache {
        etag: Some(expression.into()),
        ..Cache::default()
    }]);
    set_attribute(&request, "id", Value::from("12345"));
    set_header(&request, "If-None-Match", &format!("\"{SHA256_12345}\""));

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, entity_closure());

    listener.on_kernel_controller_arguments(&event).unwrap();
    let response = event.get_controller().call(&[entity()]).unwrap();

    assert_eq!(status(response), 304);
}

#[rstest]
#[case::method("test.getId()")]
#[case::variable("id")]
#[case::argument("args[\"test\"].getId()")]
#[case::request_attribute("request.attributes.get(\"id\")")]
fn testEtagHeader(#[case] expression: &str) {
    let request = create_request(vec![Cache {
        etag: Some(expression.into()),
        ..Cache::default()
    }]);
    set_attribute(&request, "id", Value::from("12345"));

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, entity_closure());
    listener.on_kernel_controller_arguments(&event).unwrap();

    let response = run_controller(&listener, &request, &event);

    assert_eq!(response.with(Response::get_status_code), 200);
    assert!(response.with(|r| r.headers().has("Etag")));
    assert!(header(&response, "Etag").unwrap().contains(SHA256_12345));
}

/// `$arguments['test']->getDate()` / `->getId()`.
fn call_test(arguments: &PhpArray, method: &str) -> Result<Value, Thrown> {
    match arguments.get(&Key::from("test")) {
        Some(Value::Object(test)) => test.call_method(method, &[]).unwrap(),
        _ => Ok(Value::Null),
    }
}

/// `$request->attributes->get($key)`.
fn request_attribute(request: &RequestHandle, key: &str) -> Value {
    request.with(|r| r.attributes().get(key, Value::Null))
}

#[rstest]
#[case::using_arguments(
    Dynamic::closure(|arguments, _, _| call_test(arguments, "getDate")),
    Dynamic::closure(|arguments, _, _| call_test(arguments, "getId")),
)]
#[case::using_request_attributes(
    Dynamic::closure(|_, request, _| Ok(request_attribute(request, "date"))),
    Dynamic::closure(|_, request, _| Ok(request_attribute(request, "id"))),
)]
fn testLastModifiedHeaderAndEtagHeadersClosures(
    #[case] last_modified_closure: Dynamic,
    #[case] etag_closure: Dynamic,
) {
    let request = create_request(vec![Cache {
        last_modified: Some(last_modified_closure),
        etag: Some(etag_closure),
        ..Cache::default()
    }]);
    set_attribute(&request, "date", aug_23_2013());
    set_attribute(&request, "id", Value::from("12345"));

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, entity_closure());
    listener.on_kernel_controller_arguments(&event).unwrap();

    let response = run_controller(&listener, &request, &event);

    assert_eq!(response.with(Response::get_status_code), 200);
    assert!(response.with(|r| r.headers().has("Last-Modified")));
    assert_eq!(
        header(&response, "Last-Modified").as_deref(),
        Some("Fri, 23 Aug 2013 00:00:00 GMT")
    );
    assert!(response.with(|r| r.headers().has("Etag")));
    assert!(header(&response, "Etag").unwrap().contains(SHA256_12345));
}

fn gmt(timestamp: i64) -> DateTimeImmutable {
    DateTimeImmutable::from_timestamp(timestamp, 0, TimeZone::Gmt)
}

#[test]
fn testConfigurationDoesNotOverrideAlreadySetResponseHeaders() {
    let request = create_request(vec![Cache {
        expires: Some("Fri, 24 Aug 2013 00:00:00 GMT".to_owned()),
        maxage: Some("15".into()),
        smaxage: Some("15".into()),
        vary: vec!["foobar".to_owned()],
        last_modified: Some("Fri, 24 Aug 2013 00:00:00 GMT".into()),
        etag: Some("\"12345\"".into()),
        ..Cache::default()
    }]);

    let response = Handle::new(Response::default());
    response.with_mut(|r| {
        r.set_etag(Some(b"\"54321\""), false).unwrap();
        r.set_last_modified(Some(&gmt(1_408_752_000))).unwrap();
        r.set_expires(Some(&gmt(1_408_838_400))).unwrap();
        r.set_shared_max_age(30).unwrap();
        r.set_max_age(30).unwrap();
        r.set_vary(vec!["foobaz"], true).unwrap();
    });

    let listener = CacheAttributeListener::new();
    let response_event = create_event_mock(&request, &response);
    listener.on_kernel_response(&response_event).unwrap();

    assert_eq!(header(&response, "ETag").as_deref(), Some("\"54321\""));
    assert_eq!(
        response.with(|r| r.get_last_modified().unwrap().unwrap().timestamp()),
        1_408_752_000
    );
    assert_eq!(
        response.with(|r| r.get_expires().unwrap().unwrap().timestamp()),
        1_408_838_400
    );
    assert_eq!(directive(&response, "s-maxage"), Value::from("30"));
    assert_eq!(max_age(&response), Some(30));
    assert_eq!(vary(&response), ["foobaz", "foobar"]);
}

#[test]
fn testAttribute() {
    let f = Fixture::new();
    let request = Handle::new(Request::default());
    let event = ControllerArgumentsEvent::with_controller(
        get_kernel(),
        cache_attribute_controller("foo"),
        Vec::new(),
        request.clone(),
        None,
    );
    f.listener.on_kernel_controller_arguments(&event).unwrap();

    let response = Handle::new(Response::default());
    f.listener
        .on_kernel_response(&create_event_mock(&request, &response))
        .unwrap();

    assert_eq!(max_age(&response), Some(METHOD_SMAXAGE));

    let request = Handle::new(Request::default());
    let event = ControllerArgumentsEvent::with_controller(
        get_kernel(),
        cache_attribute_controller("bar"),
        Vec::new(),
        request.clone(),
        None,
    );
    f.listener.on_kernel_controller_arguments(&event).unwrap();

    let response = Handle::new(Response::default());
    f.listener
        .on_kernel_response(&create_event_mock(&request, &response))
        .unwrap();

    assert_eq!(max_age(&response), Some(CLASS_SMAXAGE));
}

#[rstest]
#[case::no_vary_headers_at_all(&[], &["X-Foo"], &["X-Foo"])]
#[case::response_varies_on_accept_language(
    &["Accept-Language"],
    &["X-Bar"],
    &["Accept-Language", "X-Bar"]
)]
#[case::response_varies_on_several_headers(
    &["Accept", "User-Agent"],
    &["X-Baz"],
    &["Accept", "User-Agent", "X-Baz"]
)]
#[case::header_names_are_compared_case_insensitively(
    &["accept"],
    &["Accept", "Origin"],
    &["accept", "Origin"]
)]
#[case::cache_vary_is_empty(&["X-Existing"], &[], &["X-Existing"])]
#[case::response_varies_on_star(&["*"], &["X-Foo"], &["*"])]
#[case::cache_varies_on_star(&["Accept"], &["*"], &["*"])]
fn testVaryHeaderIsMerged(
    #[case] response_vary: &[&str],
    #[case] cache_vary: &[&str],
    #[case] expected_vary: &[&str],
) {
    let request = create_request(vec![varying(cache_vary)]);

    let response = Handle::new(Response::default());
    response
        .with_mut(|r| r.set_vary(response_vary.to_vec(), true).map(|_| ()))
        .unwrap();

    let listener = CacheAttributeListener::new();
    listener
        .on_kernel_response(&create_event_mock(&request, &response))
        .unwrap();

    assert_eq!(vary(&response), expected_vary);
}

/// `new Cache(vary: $vary)`.
fn varying(vary: &[&str]) -> Cache {
    Cache {
        vary: vary.iter().map(|&v| v.to_owned()).collect(),
        ..Cache::default()
    }
}

/// `new Cache(smaxage: 60)`.
fn smaxage_60() -> Cache {
    Cache {
        smaxage: Some(60.into()),
        ..Cache::default()
    }
}

/// `new Cache(public: false)`.
fn public_false() -> Cache {
    Cache {
        public: Some(false),
        ..Cache::default()
    }
}

#[test]
fn testVaryHeaderOfSeveralAttributesIsMerged() {
    let f = Fixture::new();
    let request = create_request(vec![varying(&["Accept"]), varying(&["accept", "Origin"])]);

    f.listener
        .on_kernel_response(&create_event_mock(&request, &f.response))
        .unwrap();

    assert_eq!(vary(&f.response), ["accept", "Origin"]);
}

#[test]
fn testSharedMaxAgeDoesNotMakeAPrivateResponsePublic() {
    let f = Fixture::new();
    f.response
        .with_mut(|r| r.set_private().map(|_| ()))
        .unwrap();

    f.listener
        .on_kernel_response(&create_event_mock(
            &create_request(vec![smaxage_60()]),
            &f.response,
        ))
        .unwrap();

    assert!(has_directive(&f.response, "private"));
    assert!(!has_directive(&f.response, "public"));
    assert_eq!(directive(&f.response, "s-maxage"), Value::from("60"));
}

/// The response of `$cache` is private, not public.
fn assert_private(caches: Vec<Cache>) {
    let f = Fixture::new();
    f.listener
        .on_kernel_response(&create_event_mock(&create_request(caches), &f.response))
        .unwrap();

    assert!(has_directive(&f.response, "private"));
    assert!(!has_directive(&f.response, "public"));
}

#[test]
fn testResponseIsPrivateIfConfigurationIsPublicFalseAndSharedMaxAgeIsSet() {
    assert_private(vec![Cache {
        public: Some(false),
        ..smaxage_60()
    }]);
}

#[test]
fn testResponseIsPrivateIfClassConfigurationIsPublicFalseAndMethodConfigurationSetsSharedMaxAge() {
    assert_private(vec![public_false(), smaxage_60()]);
}

#[test]
fn testResponseIsPrivateIfMethodConfigurationIsPublicFalseAndClassConfigurationSetsSharedMaxAge() {
    assert_private(vec![smaxage_60(), public_false()]);
}

#[rstest]
#[case(
    "Europe/Paris",
    "2026-10-25 02:30:00 +02:00",
    "+30 seconds",
    "Sun, 25 Oct 2026 00:30:30 GMT"
)]
#[case(
    "America/Los_Angeles",
    "2026-11-01 01:10:00 -08:00",
    "+30 minutes",
    "Sun, 01 Nov 2026 09:40:00 GMT"
)]
#[case(
    "Europe/Paris",
    "2026-10-25 02:30:00 +02:00",
    "tomorrow",
    "Sun, 25 Oct 2026 23:00:00 GMT"
)]
#[case(
    "Europe/Paris",
    "2026-10-25 02:30:00 +02:00",
    "2026-12-01",
    "Mon, 30 Nov 2026 23:00:00 GMT"
)]
#[case(
    "Europe/Paris",
    "2026-10-25 02:30:00 +02:00",
    "Fri, 24 Aug 2029 00:00:00 GMT",
    "Fri, 24 Aug 2029 00:00:00 GMT"
)]
fn testExpiresDuringTheRepeatedHourOfADaylightSavingTimeChange(
    #[case] timezone: &str,
    #[case] now: &str,
    #[case] expires: &str,
    #[case] expected: &str,
) {
    let _timezone = DefaultTimezone::save();
    let f = Fixture::new();
    datetime::date_default_timezone_set(timezone);
    let _clock = php2rs_compatibility_tools::value::clock::mock(
        php2rs_compatibility_tools::date::DateTimeImmutable::new(now, None)
            .unwrap()
            .get_timestamp(),
    );

    f.set_cache(Cache {
        expires: Some(expires.to_owned()),
        ..Cache::default()
    });

    f.listener.on_kernel_response(&f.event).unwrap();

    assert_eq!(header(&f.response, "Expires").as_deref(), Some(expected));
}

#[test]
fn testAttributeRespectsExplicitPrivateFromController() {
    let f = Fixture::new();
    let request = create_request(vec![Cache {
        public: Some(true),
        ..Cache::default()
    }]);
    let response = Handle::new(Response::default());
    response.with_mut(|r| r.set_private().map(|_| ())).unwrap();

    f.listener
        .on_kernel_response(&create_event_mock(&request, &response))
        .unwrap();

    assert!(has_directive(&response, "private"));
    assert!(!has_directive(&response, "public"));
}

#[test]
fn testAttributeRespectsExplicitPublicFromController() {
    let f = Fixture::new();
    let request = create_request(vec![Cache {
        public: Some(false),
        ..Cache::default()
    }]);
    let response = Handle::new(Response::default());
    response.with_mut(|r| r.set_public().map(|_| ())).unwrap();

    f.listener
        .on_kernel_response(&create_event_mock(&request, &response))
        .unwrap();

    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
}

/// `$arguments['test']->getDate()` compared with now.
fn date_is_past(arguments: &PhpArray) -> Result<bool, Thrown> {
    let date = call_test(arguments, "getDate")?;
    let timestamp = date
        .as_object()
        .and_then(|o| o.downcast_ref::<DateTimeImmutable>())
        .map_or(0, DateTimeImmutable::timestamp);
    Ok(timestamp <= php2rs_compatibility_tools::value::clock::time())
}

/// `$controller->cache`.
fn controller_cache(controller: &Value) -> bool {
    controller
        .as_object()
        .and_then(|o| o.property(b"cache"))
        .is_some_and(|v| v.is_truthy())
}

#[rstest]
#[case::expression(
    "args[\"test\"].getId() <= 0".into(),
    "args[\"test\"].getId() > 0".into(),
    false,
    false,
    true,
    true
)]
#[case::expression_using_a_constant(
    "constant(\"PHP_INT_SIZE\") <= 0".into(),
    "constant(\"PHP_INT_SIZE\") > 0".into(),
    false,
    false,
    true,
    true
)]
#[case::expression_accessing_controller(
    "this.cache".into(),
    "not this.cache".into(),
    true,
    true,
    false,
    false
)]
#[case::closure(
    Dynamic::closure(|arguments, _, _| date_is_past(arguments).map(Value::Bool)),
    Dynamic::closure(|arguments, _, _| date_is_past(arguments).map(|past| Value::Bool(!past))),
    true,
    true,
    false,
    false
)]
#[case::closure_accessing_controller(
    Dynamic::closure(|_, _, controller| Ok(Value::Bool(controller_cache(controller)))),
    Dynamic::closure(|_, _, controller| Ok(Value::Bool(!controller_cache(controller)))),
    true,
    true,
    false,
    false
)]
fn testCacheAppliedOnlyWhenIfEvaluatesToTrue(
    #[case] if1: Dynamic,
    #[case] if2: Dynamic,
    #[case] s_max_age: bool,
    #[case] public: bool,
    #[case] max_age: bool,
    #[case] private: bool,
) {
    let request = create_request(vec![
        Cache {
            smaxage: Some("1 days".into()),
            public: Some(true),
            r#if: if1,
            ..Cache::default()
        },
        Cache {
            maxage: Some("10 days".into()),
            public: Some(false),
            r#if: if2,
            ..Cache::default()
        },
    ]);

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, test_controller(true));
    listener.on_kernel_controller_arguments(&event).unwrap();

    let response = run_controller(&listener, &request, &event);

    assert_eq!(response.with(Response::get_status_code), 200);

    assert_eq!(has_directive(&response, "s-maxage"), s_max_age);
    assert_eq!(has_directive(&response, "public"), public);
    assert_eq!(has_directive(&response, "max-age"), max_age);
    assert_eq!(has_directive(&response, "private"), private);
}

#[test]
fn testErrorIsThrownWhenIfEvaluatesToNonBool() {
    let request = create_request(vec![Cache {
        smaxage: Some("1 days".into()),
        public: Some(true),
        r#if: Dynamic::closure(|_, _, _| Ok(Value::from("foo"))),
        ..Cache::default()
    }]);

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, entity_closure());

    let Err(e) = listener.on_kernel_controller_arguments(&event) else {
        panic!("a TypeError");
    };
    let thrown = php2rs_rustfony_http_kernel::exception::to_thrown(&*e);
    assert_eq!(thrown.class, "TypeError");
    assert_eq!(
        thrown.message.as_bytes(),
        format!(
            "The value of the \"$if\" option of the \"{}\" attribute must evaluate to a boolean, \"string\" given.",
            cache_attribute::CLASS
        )
        .as_bytes()
    );
}

/// `respond()` with several attributes and a prepared response.
fn respond_to(caches: Vec<Cache>, prepare: impl FnOnce(&mut Response)) -> ResponseHandle {
    let f = Fixture::new();
    f.response.with_mut(prepare);
    f.listener
        .on_kernel_response(&create_event_mock(&create_request(caches), &f.response))
        .unwrap();
    f.response
}

/// `new Cache(maxage: $maxage, target: ...)`.
fn maxage(seconds: i64) -> Cache {
    Cache {
        maxage: Some(seconds.into()),
        ..Cache::default()
    }
}

fn target(cache: Cache, target: &[&str]) -> Cache {
    cache.with_target(target).unwrap()
}

#[test]
fn testTargetedAttributeSetsTargetedCacheControl() {
    let response = respond_to(
        vec![
            Cache {
                public: Some(true),
                ..maxage(300)
            },
            target(
                Cache {
                    maxage: Some("1 hour".into()),
                    public: Some(true),
                    must_revalidate: true,
                    stale_while_revalidate: Some(60.into()),
                    stale_if_error: Some("1 day".into()),
                    ..Cache::default()
                },
                &["CDN"],
            ),
        ],
        |_| {},
    );

    assert_eq!(
        Some("max-age=300, public"),
        header(&response, "Cache-Control").as_deref()
    );
    assert_eq!(
        Some(
            "max-age=3600, must-revalidate, public, stale-if-error=86400, stale-while-revalidate=60"
        ),
        header(&response, "CDN-Cache-Control").as_deref()
    );
}

#[test]
fn testTargetedAttributeEventSetsTargetedCacheControl() {
    let attribute = Cache {
        public: Some(false),
        no_store: Some(true),
        ..maxage(3600)
    };
    let response = handle_with(
        EventDispatcher::new(),
        &Handle::new(Request::default()),
        vec![target(attribute, &["CDN"]).value()],
        Response::default,
    );

    assert_eq!(
        Some("max-age=3600, no-store, private"),
        header(&response, "CDN-Cache-Control").as_deref()
    );
    assert!(!has_directive(&response, "max-age"));
    assert!(!has_directive(&response, "no-store"));
}

#[test]
fn testTargetedAttributeDoesNotOverrideDirectivesAlreadySet() {
    let response = respond_to(
        vec![
            target(
                Cache {
                    public: Some(true),
                    stale_while_revalidate: Some(60.into()),
                    stale_if_error: Some(60.into()),
                    ..maxage(3600)
                },
                &["CDN"],
            ),
            target(
                Cache {
                    stale_while_revalidate: Some(30.into()),
                    ..Cache::default()
                },
                &["CDN"],
            ),
        ],
        |response| {
            response
                .cache_control("CDN")
                .unwrap()
                .set_max_age(600)
                .unwrap()
                .set_private()
                .unwrap();
        },
    );

    assert_eq!(
        Some("max-age=600, private, stale-if-error=60, stale-while-revalidate=30"),
        header(&response, "CDN-Cache-Control").as_deref()
    );
}

#[test]
fn testTargetedAttributeSetsEachTarget() {
    let response = respond_to(
        vec![target(
            Cache {
                stale_if_error: Some(60.into()),
                ..maxage(3600)
            },
            &["CDN", "Fastly"],
        )],
        |_| {},
    );

    assert!(!has_directive(&response, "max-age"));
    assert_eq!(
        Some("max-age=3600, stale-if-error=60"),
        header(&response, "CDN-Cache-Control").as_deref()
    );
    assert_eq!(
        Some("max-age=3600, stale-if-error=60"),
        header(&response, "Fastly-Cache-Control").as_deref()
    );
}

#[test]
fn testTargetedAttributeDoesNotOverrideDirectivesAlreadySetPerTarget() {
    let response = respond_to(
        vec![
            target(
                Cache {
                    stale_if_error: Some(60.into()),
                    ..maxage(3600)
                },
                &["CDN", "Fastly"],
            ),
            target(maxage(60), &["Fastly"]),
        ],
        |response| {
            response
                .cache_control("CDN")
                .unwrap()
                .set_max_age(600)
                .unwrap();
        },
    );

    assert_eq!(
        Some("max-age=600, stale-if-error=60"),
        header(&response, "CDN-Cache-Control").as_deref()
    );
    assert_eq!(
        Some("max-age=60, stale-if-error=60"),
        header(&response, "Fastly-Cache-Control").as_deref()
    );
}

#[test]
fn testTargetedAttributeIsIgnoredWhenIfIsFalse() {
    let response = respond_to(
        vec![target(
            Cache {
                r#if: false.into(),
                ..maxage(3600)
            },
            &["CDN"],
        )],
        |_| {},
    );

    assert_eq!(None, header(&response, "CDN-Cache-Control"));
}

#[rstest]
#[case::private("private", "max-age=60, private")]
#[case::no_store("no-store", "max-age=60, no-store, private")]
fn testTargetedAttributeDoesNotMakeCacheableAResponseThatIsNotStorableBySharedCaches(
    #[case] directive: &str,
    #[case] expected: &str,
) {
    let response = respond_to(
        vec![
            maxage(60),
            target(
                Cache {
                    public: Some(true),
                    no_store: Some(false),
                    ..maxage(3600)
                },
                &["CDN", "Fastly"],
            ),
        ],
        |response| {
            response
                .headers_mut()
                .add_cache_control_directive(directive, Value::Bool(true))
                .unwrap();
        },
    );

    for name in ["Cache-Control", "CDN-Cache-Control", "Fastly-Cache-Control"] {
        assert_eq!(Some(expected), header(&response, name).as_deref(), "{name}");
    }
}

/// `new Response('', 200, ['Cache-Control' => 'no-store'])`.
fn no_store_response() -> Response {
    let headers = ResponseHeaderBag::new([(
        b"Cache-Control".to_vec(),
        HeaderValues::from(PhpString::from("no-store")),
    )])
    .unwrap();
    Response::new(Some(""), 200, headers).unwrap()
}

/// `target: 'CDN'` with `maxage: 3600`.
fn cdn_3600() -> Cache {
    target(maxage(3600), &["CDN"])
}

fn stale_if_error_60() -> Cache {
    Cache {
        stale_if_error: Some(60.into()),
        ..Cache::default()
    }
}

#[rstest]
#[case::private(vec![cdn_3600()], private_response, "private")]
#[case::private_and_public_target(
    vec![Cache { public: Some(true), ..cdn_3600() }], private_response, "private"
)]
#[case::no_store(vec![cdn_3600()], no_store_response, "no-store, private")]
#[case::no_store_and_no_store_false_target(
    vec![Cache { no_store: Some(false), ..cdn_3600() }], no_store_response, "no-store, private"
)]
#[case::target_declared_last(
    vec![maxage(60), cdn_3600()], private_response, "max-age=60, private"
)]
#[case::target_declared_first(
    vec![cdn_3600(), maxage(60)], private_response, "max-age=60, private"
)]
#[case::same_target_twice(
    vec![cdn_3600(), target(stale_if_error_60(), &["CDN"])], private_response, "private"
)]
#[case::target_with_if_expression(
    vec![Cache { r#if: "true".into(), ..cdn_3600() }], private_response, "private"
)]
#[case::target_and_etag(vec![etag_12345(), cdn_3600()], private_response, "private")]
fn testKernelDoesNotLetTargetedAttributesMakeCacheableAResponseThatIsNotStorableBySharedCaches(
    #[case] attributes: Vec<Cache>,
    #[case] response: fn() -> Response,
    #[case] expected: &str,
) {
    let response = handle_with(
        EventDispatcher::new(),
        &Handle::new(Request::default()),
        attributes.into_iter().map(Cache::value).collect(),
        response,
    );

    assert_eq!(
        Some(expected),
        header(&response, "Cache-Control").as_deref()
    );
    assert_eq!(
        Some(expected),
        header(&response, "CDN-Cache-Control").as_deref()
    );
}

/// A private response with `CDN-Cache-Control: max-age=600`.
fn private_response_with_target() -> Response {
    let mut response = private_response();
    response
        .cache_control("CDN")
        .unwrap()
        .set_max_age(600)
        .unwrap();
    response
}

#[rstest]
#[case::public_false_declared_first(
    vec![Cache { public: Some(false), ..maxage(60) }, cdn_3600()],
    Response::default, "max-age=60, private", "max-age=3600"
)]
#[case::public_false_declared_last(
    vec![cdn_3600(), Cache { public: Some(false), ..maxage(60) }],
    Response::default, "max-age=60, private", "max-age=3600"
)]
#[case::no_store_true(
    vec![Cache { no_store: Some(true), ..Cache::default() }, cdn_3600()],
    Response::default, "no-store, private", "max-age=3600"
)]
#[case::targeted_field_set_by_the_controller(
    vec![target(stale_if_error_60(), &["CDN"])],
    private_response_with_target, "private", "max-age=600, stale-if-error=60"
)]
fn testKernelAppliesTargetedAttributesWhenTheControllerLetsSharedCachesStoreTheResponse(
    #[case] attributes: Vec<Cache>,
    #[case] response: fn() -> Response,
    #[case] expected_cache_control: &str,
    #[case] expected_cdn_cache_control: &str,
) {
    let response = handle_with(
        EventDispatcher::new(),
        &Handle::new(Request::default()),
        attributes.into_iter().map(Cache::value).collect(),
        response,
    );

    assert_eq!(
        Some(expected_cache_control),
        header(&response, "Cache-Control").as_deref()
    );
    assert_eq!(
        Some(expected_cdn_cache_control),
        header(&response, "CDN-Cache-Control").as_deref()
    );
}

#[test]
fn testKernelEvaluatesTheAttributeForEachRequest() {
    let kernel = create_kernel(Arc::new(EventDispatcher::new()));
    let attribute = Cache {
        etag: Some("id".into()),
        ..Cache::default()
    };
    let controller =
        Controller::new(|_| Ok(ControllerResult::Response(Handle::new(Response::default()))))
            .with_attributes([attribute.value()]);
    let controller = Value::new_object(ClosureObject::anonymous(controller, Vec::<String>::new()));

    let etags = ["1", "2"].map(|id| {
        let request = Handle::new(Request::default());
        set_attribute(&request, "_controller", controller.clone());
        set_attribute(&request, "id", Value::from(id));
        let response = kernel.handle(&request, MAIN_REQUEST, true).unwrap();
        header(&response, "Etag").unwrap()
    });

    // `hash('sha256', '1')` and `hash('sha256', '2')`
    assert_eq!(
        [
            "\"6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b\"",
            "\"d4735e3a265e16eee03f59718b9b5d03019c07d8b6c51f90da3a666eec13ab35\"",
        ],
        etags.each_ref().map(String::as_str)
    );
}

/// `createKernel($dispatcher)`.
fn create_kernel(dispatcher: Arc<EventDispatcher>) -> Arc<HttpKernel> {
    dispatcher
        .add_subscriber(Arc::new(ControllerAttributesListener::new(vec![
            (
                KernelEvents::CONTROLLER_ARGUMENTS.to_owned(),
                vec![
                    cache_attribute::CLASS.to_owned(),
                    BAZ.to_owned(),
                    IsSignatureValid::CLASS.to_owned(),
                ],
            ),
            (
                KernelEvents::RESPONSE.to_owned(),
                vec![cache_attribute::CLASS.to_owned()],
            ),
        ])))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(CacheAttributeListener::new()))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(IsSignatureValidAttributeListener::new(Arc::new(
            UriSigner::new("foobar", None, None, None).unwrap(),
        ))))
        .unwrap();

    HttpKernel::new(
        dispatcher,
        Arc::new(ControllerResolver::new(
            Arc::new(ClassRegistry::new()),
            None,
        )),
        Options {
            request_stack: None,
            argument_resolver: Arc::new(ArgumentResolver::default()),
            handle_all_throwables: false,
        },
    )
}

#[test]
fn testKernelSetsTheCacheHeadersOnANotModifiedResponse() {
    let request = Handle::new(Request::default());
    set_header(&request, "If-None-Match", &format!("\"{SHA256_12345}\""));
    let attribute = Cache {
        maxage: Some(60.into()),
        public: Some(true),
        etag: Some("\"12345\"".into()),
        ..Cache::default()
    };
    let controller =
        Controller::new(|_| Ok(ControllerResult::Response(Handle::new(Response::default()))))
            .with_attributes([attribute.value()]);
    set_attribute(
        &request,
        "_controller",
        Value::new_object(ClosureObject::anonymous(controller, Vec::<String>::new())),
    );

    let response = create_kernel(Arc::new(EventDispatcher::new()))
        .handle(&request, MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(response.with(Response::get_status_code), 304);
    assert_eq!(
        header(&response, "Cache-Control").as_deref(),
        Some("max-age=60, public")
    );
}

#[test]
fn expression_objects_are_evaluated() {
    // Not upstream's: an `Expression` object is evaluated like a string.
    let request = create_request(vec![Cache {
        etag: Some(Expression::new("id").into()),
        ..Cache::default()
    }]);
    set_attribute(&request, "id", Value::from("12345"));

    let listener = CacheAttributeListener::new();
    let event = controller_arguments_event(&request, entity_closure());
    listener.on_kernel_controller_arguments(&event).unwrap();

    let response = run_controller(&listener, &request, &event);
    assert!(header(&response, "Etag").unwrap().contains(SHA256_12345));
}

/// Handles a request whose controller is a closure with `attributes` that
/// returns `response()`.
fn handle_with(
    dispatcher: EventDispatcher,
    request: &RequestHandle,
    attributes: Vec<Value>,
    response: fn() -> Response,
) -> ResponseHandle {
    let controller =
        Controller::new(move |_| Ok(ControllerResult::Response(Handle::new(response()))))
            .with_attributes(attributes);
    set_attribute(
        request,
        "_controller",
        Value::new_object(ClosureObject::anonymous(controller, Vec::<String>::new())),
    );
    create_kernel(Arc::new(dispatcher))
        .handle(request, MAIN_REQUEST, true)
        .unwrap()
}

/// `(new Response())->setPrivate()`.
fn private_response() -> Response {
    let mut response = Response::default();
    response.set_private().unwrap();
    response
}

#[rstest]
#[case::private_response(vec![smaxage_60()], private_response)]
#[case::public_false(vec![Cache { public: Some(false), ..smaxage_60() }], Response::default)]
#[case::public_false_first(vec![public_false(), smaxage_60()], Response::default)]
#[case::public_false_last(vec![smaxage_60(), public_false()], Response::default)]
fn testKernelKeepsTheResponsePrivateWhenAnAttributeSetsSharedMaxAge(
    #[case] attributes: Vec<Cache>,
    #[case] response: fn() -> Response,
) {
    let response = handle_with(
        EventDispatcher::new(),
        &Handle::new(Request::default()),
        attributes.into_iter().map(Cache::value).collect(),
        response,
    );

    assert_eq!(
        header(&response, "Cache-Control").as_deref(),
        Some("private, s-maxage=60")
    );
}

/// The dispatcher whose `Baz` listener throws `new
/// NotFoundHttpException()`, answered with `new Response('', 404)`.
fn denying_dispatcher() -> EventDispatcher {
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            &format!("{}.{BAZ}", KernelEvents::CONTROLLER_ARGUMENTS),
            Listener::closure(|_, _, _| {
                Err(Box::new(
                    HttpException::new(404, HttpArgs::default()).throwable(),
                ))
            }),
            0,
        )
        .unwrap();
    dispatcher
        .add_listener(
            KernelEvents::EXCEPTION,
            Listener::closure(|event, _, _| {
                let mut response = Response::default();
                response.set_status_code(404, None).unwrap();
                event
                    .downcast_mut::<ExceptionEvent>()
                    .unwrap()
                    .set_response(Handle::new(response));
                Ok(())
            }),
            0,
        )
        .unwrap();
    dispatcher
}

fn assert_denied(response: &ResponseHandle) {
    assert_eq!(404, response.with(Response::get_status_code));
    assert!(!has_directive(response, "public"));
    assert!(!has_directive(response, "s-maxage"));
    assert_eq!(None, header(response, "ETag"));
}

/// `new Cache(etag: '"12345"')`.
fn etag_12345() -> Cache {
    Cache {
        etag: Some("\"12345\"".into()),
        ..Cache::default()
    }
}

#[test]
fn testKernelIgnoresTheAttributesDeclaredAfterOneThatDeniesTheRequest() {
    let shared = Cache {
        public: Some(true),
        smaxage: Some(600.into()),
        r#if: "false".into(),
        ..Cache::default()
    };
    let response = handle_with(
        denying_dispatcher(),
        &Handle::new(Request::default()),
        vec![baz(), shared.value(), etag_12345().value()],
        Response::default,
    );

    assert_denied(&response);
}

#[rstest]
#[case(None)]
#[case(Some("*"))]
fn testKernelIgnoresTheAttributesDeclaredBeforeOneThatDeniesTheRequest(
    #[case] if_none_match: Option<&str>,
) {
    let request = Handle::new(Request::default());
    if let Some(value) = if_none_match {
        set_header(&request, "If-None-Match", value);
    }
    let cache = Cache {
        public: Some(true),
        smaxage: Some(600.into()),
        ..etag_12345()
    };
    let response = handle_with(
        denying_dispatcher(),
        &request,
        vec![cache.value(), baz()],
        Response::default,
    );

    assert_denied(&response);
}

#[test]
fn testKernelHandlesTheAttributesDeclaredAfterCacheBeforeAnsweringNotModified() {
    let dispatcher = EventDispatcher::new();
    let handled = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&handled);
    dispatcher
        .add_listener(
            &format!("{}.{BAZ}", KernelEvents::CONTROLLER_ARGUMENTS),
            Listener::closure(move |_, _, _| {
                seen.store(true, Ordering::SeqCst);
                Ok(())
            }),
            0,
        )
        .unwrap();

    let request = Handle::new(Request::default());
    set_header(&request, "If-None-Match", "*");
    let response = handle_with(
        dispatcher,
        &request,
        vec![etag_12345().value(), baz()],
        Response::default,
    );

    assert!(handled.load(Ordering::SeqCst));
    assert_eq!(304, response.with(Response::get_status_code));
    assert_eq!(
        header(&response, "ETag"),
        Some(format!("\"{SHA256_12345}\""))
    );
}

#[test]
fn testKernelEvaluatesAllTheAttributesBeforeAnsweringNotModified() {
    let request = Handle::new(Request::default());
    set_header(&request, "If-None-Match", &format!("\"{SHA256_12345}\""));
    set_attribute(&request, "date", aug_23_2013());
    let dated = Cache {
        maxage: Some(60.into()),
        public: Some(true),
        last_modified: Some("request.attributes.get(\"date\")".into()),
        ..Cache::default()
    };
    let response = handle_with(
        EventDispatcher::new(),
        &request,
        vec![etag_12345().value(), dated.value()],
        Response::default,
    );

    assert_eq!(304, response.with(Response::get_status_code));
    assert_eq!(
        header(&response, "Cache-Control").as_deref(),
        Some("max-age=60, public")
    );
    assert_eq!(
        header(&response, "Last-Modified").as_deref(),
        Some("Fri, 23 Aug 2013 00:00:00 GMT")
    );
}

/// The attributes of `provideControllersThatHandleTheFailureOfAnAttribute()`.
#[rstest]
#[case::cache_first(true)]
#[case::cache_last(false)]
fn testKernelCallsTheControllerThatHandlesTheFailureOfAnAttributeInsteadOfAnsweringNotModified(
    #[case] cache_first: bool,
) {
    let mut attributes = vec![etag_12345().value(), IsSignatureValid::new(&[]).object()];
    if !cache_first {
        attributes.reverse();
    }
    // `static fn (?SignedUriException $e = null) => new Response('', $e ? 403 : 200)`
    let controller = Controller::new(|arguments| {
        let status = if arguments[0].is_null() { 200 } else { 403 };
        let headers = ResponseHeaderBag::new(Vec::<(&str, HeaderValues)>::new()).unwrap();
        Ok(ControllerResult::Response(Handle::new(
            Response::new(Some(PhpString::from("")), status, headers).unwrap(),
        )))
    })
    .with_attributes(attributes)
    .with_parameters([Parameter::new("e")
        .typed("Symfony\\Component\\HttpFoundation\\Exception\\SignedUriException")
        .nullable()
        .with_default(Value::Null)]);
    let request = Handle::new(Request::default());
    set_header(&request, "If-None-Match", "*");
    set_attribute(
        &request,
        "_controller",
        Value::new_object(ClosureObject::anonymous(controller, Vec::<String>::new())),
    );

    let response = create_kernel(Arc::new(EventDispatcher::new()))
        .handle(&request, MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(403, response.with(Response::get_status_code));
}

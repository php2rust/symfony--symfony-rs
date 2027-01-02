//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\RequestDataCollectorTest.php.
//!
//! `testItCollectsTheSessionTraceProperly` and
//! `testItDoesNotReportItsOwnSessionReadsAsUsages` are n/a: `collectSessionUsage()`
//! reads `debug_backtrace()`, which Rust has no equivalent of.
//!
//! `parseController()` reads PHP reflection: the tests give it a
//! [`SourceReflector`] that answers from upstream's `DummyController.php`
//! fixture and test file, as `\ReflectionMethod` and `\ReflectionClass`
//! do (the line of a declaration is the line it starts on). PHP's
//! `collect()` is `collect_response()` here (it sets cookies on the
//! response).
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/RequestDataCollectorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::stream::fopen;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult};
use php2rs_rustfony_http_kernel::data_collector::request_data_collector::{
    ClosureSource, Source, SourceReflector,
};
use php2rs_rustfony_http_kernel::data_collector::{
    DataCollectorInterface, LateDataCollectorInterface, RequestDataCollector,
};
use php2rs_rustfony_http_kernel::event::{ControllerEvent, ResponseEvent};
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use php2rs_rustfony_http_kernel::profiler::collector::collector;
use php2rs_rustfony_http_kernel::profiler::{Find, ProfileRef, Profiler, ProfilerStorageInterface};
use php2rs_rustfony_http_kernel::profiler_listener::ProfilerListener;
use php2rs_rustfony_http_kernel::session_listener::SessionListener;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface, EventDispatcher, EventDispatcherInterface, Listener,
};
use symfony_http_foundation::cookie::{Cookie, Expire, Options};
use symfony_http_foundation::header_bag::Cookies;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::flash_bag_aware_session_interface::FlashBagAwareSessionInterface;
use symfony_var_dumper::Data;

use crate::event_fixtures::kernel;
use crate::sessions::session;

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

const DUMMY_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\DataCollector\\DummyController";
const TEST_CLASS: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\DataCollector\\RequestDataCollectorTest";

/// `__FILE__` of this test, the file the `resource` attribute opens.
const THIS_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/request_data_collector_test.rs"
);

/// Upstream's `Tests` directory.
fn upstream_tests() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/http-kernel/Tests"
    )
    .to_owned()
}

/// Upstream's `DummyController.php`.
fn dummy_controller_file() -> String {
    format!(
        "{}/Fixtures/DataCollector/DummyController.php",
        upstream_tests()
    )
}

/// Upstream's `RequestDataCollectorTest.php` (its `__FILE__`).
fn upstream_test_file() -> String {
    format!(
        "{}/DataCollector/RequestDataCollectorTest.php",
        upstream_tests()
    )
}

/// Whether `upstream/` is fetched; a note on stderr when it is not.
fn upstream_fetched() -> bool {
    let fetched = std::path::Path::new(&dummy_controller_file()).is_file();
    if !fetched {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
    }
    fetched
}

/// The 1-based line of `file` that contains `needle`; 0 when `upstream/`
/// is not fetched (the test is then skipped).
fn line_of(file: &str, needle: &str) -> i64 {
    let Ok(text) = std::fs::read_to_string(file) else {
        return 0;
    };
    let index = text
        .lines()
        .position(|line| line.contains(needle))
        .expect("the declaration is in the file");
    i64::try_from(index).expect("small") + 1
}

/// `DummyController`: a method has the line of its `function` keyword
/// (its doc comment is not part of it).
fn method_source(method: &str) -> Option<Source> {
    ["staticControllerMethod", "regularCallable"]
        .contains(&method)
        .then(|| Source {
            file: Value::string(dummy_controller_file()),
            line: Value::Int(line_of(
                &dummy_controller_file(),
                &format!("function {method}("),
            )),
        })
}

/// The `static fn () => 'foo'` closure of `provideControllerCallables()`.
fn closure_line() -> i64 {
    line_of(&upstream_test_file(), "static fn () => 'foo',")
}

fn closure_name() -> String {
    format!(
        "{{closure:{TEST_CLASS}::provideControllerCallables():{}}}",
        closure_line()
    )
}

/// PHP reflection of `DummyController` and of the test's closures.
struct DummyReflector;

impl SourceReflector for DummyReflector {
    fn method(&self, class: &str, method: &str) -> Option<Source> {
        (class == DUMMY_CONTROLLER)
            .then(|| method_source(method))
            .flatten()
    }

    fn is_callable(&self, class: &str, _method: &str, _on_object: bool) -> bool {
        // __call() and __callStatic()
        class == DUMMY_CONTROLLER
    }

    fn class(&self, _class: &str) -> Source {
        Source {
            file: Value::string(dummy_controller_file()),
            line: Value::Int(line_of(&dummy_controller_file(), "class DummyController")),
        }
    }

    fn closure(&self, name: &str) -> ClosureSource {
        if name == "regularCallable" {
            return ClosureSource {
                source: method_source(name).expect("a method"),
                anonymous: false,
                called_class: Some(DUMMY_CONTROLLER.to_owned()),
            };
        }
        ClosureSource {
            source: Source {
                file: Value::string(upstream_test_file()),
                line: Value::Int(closure_line()),
            },
            anonymous: true,
            called_class: None,
        }
    }
}

/// `new DummyController()`.
#[derive(Debug)]
struct DummyController;

impl PhpObject for DummyController {
    fn class(&self) -> &'static str {
        DUMMY_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `createRequest($routeParams)`.
fn create_request(route_params: PhpArray) -> RequestHandle {
    let mut request = Request::create("http://test.com/foo?bar=baz").unwrap();
    let attributes = request.attributes_mut();
    attributes.set("foo", Value::string("bar"));
    attributes.set("_route", Value::string("foobar"));
    attributes.set("_route_params", Value::Array(route_params));
    attributes.set(
        "resource",
        Value::Resource(fopen(THIS_FILE.as_bytes(), b"r").unwrap().unwrap()),
    );
    attributes.set("object", StdClass::object(PhpArray::new()));
    Handle::new(request)
}

fn name_foo() -> PhpArray {
    let mut params = PhpArray::new();
    params.insert("name", Value::string("foo"));
    params
}

#[fixture]
fn request() -> RequestHandle {
    create_request(name_foo())
}

/// `createResponse()`.
#[fixture]
fn response() -> Response {
    let mut response = Response::default();
    response.set_status_code(200, None).unwrap();
    let headers = response.headers_mut();
    headers
        .set(b"Content-Type", "application/json", true)
        .unwrap();
    headers.set(b"X-Foo-Bar", None::<&str>, true).unwrap();
    let cookie = |name: &str, value: &str, expire: Expire, path: &str, domain: Option<&str>| {
        Cookie::new(
            name,
            Options {
                value: Some(PhpString::from(value)),
                expire,
                path: Some(PhpString::from(path)),
                domain: domain.map(PhpString::from),
                secure: Some(domain.is_some()),
                http_only: true,
                raw: false,
                same_site: None,
                partitioned: false,
            },
        )
        .unwrap()
    };
    headers.set_cookie(cookie(
        "foo",
        "bar",
        Expire::Timestamp(1),
        "/foo",
        Some("localhost"),
    ));
    headers.set_cookie(cookie(
        "bar",
        "foo",
        // new \DateTimeImmutable('@946684800')
        Expire::DateTime(
            php2rs_compatibility_tools::value::datetime::DateTimeImmutable::from_fields(
                php2rs_compatibility_tools::value::datetime::Fields {
                    year: 2000,
                    month: 1,
                    day: 1,
                    ..php2rs_compatibility_tools::value::datetime::Fields::default()
                },
                php2rs_compatibility_tools::value::datetime::TimeZone::identifier("UTC").unwrap(),
            ),
        ),
        "/",
        None,
    ));
    headers.set_cookie(cookie(
        "bazz",
        "foo",
        Expire::Text(PhpString::from("2000-12-12")),
        "/",
        None,
    ));
    response
}

/// PHP's `$c->collect($request, $response)`.
fn collect(c: &mut RequestDataCollector, request: &RequestHandle, response: &mut Response) {
    c.collect_handle(request, response, None);
}

/// `injectController($collector, $controller, $request)`.
fn inject_controller(
    c: &mut RequestDataCollector,
    controller: Controller,
    request: &RequestHandle,
) {
    let event = ControllerEvent::new(kernel(), controller, request.clone(), Some(MAIN_REQUEST));
    c.on_kernel_controller(&event);
}

/// `getCookieByName($response, $name)`.
fn cookie_by_name(response: &Response, name: &str) -> Cookie {
    let Ok(Cookies::Flat(cookies)) = response.headers().get_cookies("flat") else {
        panic!("flat cookies");
    };
    cookies
        .into_iter()
        .find(|c| c.name().as_bytes() == name.as_bytes())
        .unwrap_or_else(|| panic!("Cookie named \"{name}\" is not in response"))
}

/// `$data->getValue()` of an entry, or the entry.
fn value(v: &Value) -> Value {
    Data::from_value(v).map_or_else(|| v.clone(), |d| d.get_value(false))
}

/// PHPUnit's `assertEquals()` of an array: a `Data` entry (what
/// `getValue()` gives for each entry) compares as its value.
fn loose(v: &Value) -> Value {
    match value(v) {
        Value::Array(a) => {
            let mut out = PhpArray::new();
            for (k, v) in a.iter() {
                out.insert(k.clone(), loose(v));
            }
            Value::Array(out)
        }
        other => other,
    }
}

/// `(string) $value`, `Data::__toString()` for a `Data`.
fn text(v: &Value) -> PhpString {
    Data::from_value(v).map_or_else(
        || v.to_php_string().unwrap_or_default(),
        Data::to_php_string,
    )
}

fn s(text: &str) -> Value {
    Value::string(text)
}

#[rstest]
fn testCollect(request: RequestHandle, mut response: Response) {
    let mut c = RequestDataCollector::default();

    collect(&mut c, &request, &mut response);
    c.late_collect();

    let attributes = c.get_request_attributes();

    // assertContainsEquals(__FILE__, $attributes->get('resource')): the
    // stream's cast holds its uri
    let resource = attributes.get("resource", Value::Null);
    let has_file = Data::from_value(&resource)
        .and_then(|d| d.get_iterator().ok())
        .is_some_and(|items| {
            items
                .iter()
                .any(|(_, v)| text(v).as_bytes() == THIS_FILE.as_bytes())
        });
    let object = attributes.get("object", Value::Null);
    let object_type = Data::from_value(&object).and_then(Data::get_type);
    let mut route_params = PhpArray::new();
    route_params.insert("name", s("foo"));

    assert_eq!(
        (
            "request".to_owned(),
            Value::string("html"),
            PhpString::from("foobar"),
            Value::Array(route_params),
            Value::Array(PhpArray::new()),
            PhpString::from("en"),
            true,
            Some("stdClass".to_owned()),
            PhpString::from("OK"),
            200,
            PhpString::from("application/json"),
        ),
        (
            c.get_name(),
            c.get_format(),
            c.get_route(),
            loose(&c.get_route_params()),
            c.get_session_attributes(),
            c.get_locale(),
            has_file,
            object_type,
            c.get_status_text(),
            c.get_status_code(),
            c.get_content_type(),
        )
    );
}

#[rstest]
fn testCollectWithoutRouteParams(mut response: Response) {
    let request = create_request(PhpArray::new());

    let mut c = RequestDataCollector::default();
    collect(&mut c, &request, &mut response);
    c.late_collect();

    assert_eq!(Value::Array(PhpArray::new()), c.get_route_params());
}

/// `['class' => ..., 'method' => ..., 'file' => ..., 'line' => ...]`.
fn expected(class: &str, method: Option<&str>, source: Source) -> Value {
    let mut a = PhpArray::new();
    a.insert("class", s(class));
    a.insert("method", method.map_or(Value::Null, s));
    a.insert("file", source.file);
    a.insert("line", source.line);
    Value::Array(a)
}

fn dummy() -> Value {
    Value::new_object(DummyController)
}

fn pair(target: Value, method: &str) -> Value {
    Value::Array(PhpArray::list([target, s(method)]))
}

fn callable(value: Value) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null))).with_callable(value)
}

fn regular() -> Source {
    method_source("regularCallable").unwrap()
}

fn static_method() -> Source {
    method_source("staticControllerMethod").unwrap()
}

#[rstest]
#[case::regular_callable(
    callable(pair(dummy(), "regularCallable")),
    expected(DUMMY_CONTROLLER, Some("regularCallable"), regular())
)]
#[case::closure(
    Controller::new(|_| Ok(ControllerResult::Value(s("foo")))).with_name(closure_name()),
    expected(&closure_name(), None, Source {
        file: s(&upstream_test_file()),
        line: Value::Int(closure_line()),
    })
)]
#[case::first_class_callable_closure(
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null))).with_name("regularCallable"),
    expected(DUMMY_CONTROLLER, Some("regularCallable"), regular())
)]
#[case::static_callback_as_string(
    callable(s(&format!("{DUMMY_CONTROLLER}::staticControllerMethod"))),
    expected(DUMMY_CONTROLLER, Some("staticControllerMethod"), static_method())
)]
#[case::static_callable_with_instance(
    callable(pair(dummy(), "staticControllerMethod")),
    expected(DUMMY_CONTROLLER, Some("staticControllerMethod"), static_method())
)]
#[case::static_callable_with_class_name(
    callable(pair(s(DUMMY_CONTROLLER), "staticControllerMethod")),
    expected(DUMMY_CONTROLLER, Some("staticControllerMethod"), static_method())
)]
#[case::callable_with_instance_depending_on_call(
    callable(pair(dummy(), "magicMethod")),
    expected(DUMMY_CONTROLLER, Some("magicMethod"), Source::unknown())
)]
#[case::callable_with_class_name_depending_on_call_static(
    callable(pair(s(DUMMY_CONTROLLER), "magicMethod")),
    expected(DUMMY_CONTROLLER, Some("magicMethod"), Source::unknown())
)]
#[case::invokable_controller(
    callable(dummy()),
    expected(DUMMY_CONTROLLER, None, DummyReflector.class(DUMMY_CONTROLLER))
)]
fn testControllerInspection(
    request: RequestHandle,
    mut response: Response,
    #[case] controller: Controller,
    #[case] expected: Value,
) {
    if !upstream_fetched() {
        return;
    }
    let mut c = RequestDataCollector::default().with_reflector(Arc::new(DummyReflector));
    inject_controller(&mut c, controller, &request);
    collect(&mut c, &request, &mut response);
    c.late_collect();

    let controller = c.get_controller();
    let actual =
        Data::from_value(&controller).map_or_else(|| controller.clone(), |d| d.get_value(true));
    assert_eq!(expected, actual);
}

#[rstest]
fn testItIgnoresInvalidCallables(request: RequestHandle) {
    request.with_mut(|r| {
        r.attributes_mut().set("_controller", s("Foo::bar"));
        r.set_session(Arc::new(session()));
        r.get_session().unwrap().start().unwrap();
    });
    let mut response: Response = RedirectResponse::new("/", 302, Vec::<(&str, &str)>::new())
        .unwrap()
        .into();

    let mut c = RequestDataCollector::default();
    collect(&mut c, &request, &mut response);

    assert_eq!(s("n/a"), c.get_controller());
}

#[rstest]
fn testItAddsRedirectedAttributesWhenRequestContainsSpecificCookie(
    request: RequestHandle,
    response: Response,
) {
    request.with_mut(|r| {
        let mut cookies = PhpArray::new();
        cookies.insert("sf_redirect", s("{}"));
        r.cookies_mut().add(cookies).unwrap();
    });

    let event = ResponseEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        Handle::new(response),
        None,
    );
    RequestDataCollector::default().on_kernel_response(&event);

    assert_eq!(
        Value::Bool(true),
        request.with(|r| r.attributes().get("_redirected", Value::Null))
    );
}

#[rstest]
fn testItSetsARedirectCookieIfTheResponseIsARedirection(
    request: RequestHandle,
    mut response: Response,
) {
    let mut c = RequestDataCollector::default();

    response.set_status_code(302, None).unwrap();
    response
        .headers_mut()
        .set(b"Location", "/somewhere-else", true)
        .unwrap();

    collect(&mut c, &request, &mut response);
    c.late_collect();

    let cookie = cookie_by_name(&response, "sf_redirect");

    assert_eq!(
        (true, Some("lax"), false),
        (
            cookie
                .value()
                .is_some_and(|v| Value::String(v.clone()).is_truthy()),
            cookie
                .same_site()
                .map(symfony_http_foundation::cookie::SameSite::as_str),
            cookie.is_secure(),
        )
    );
}

#[rstest]
fn testItCollectsTheRedirectionAndClearTheCookie(request: RequestHandle, mut response: Response) {
    let mut c = RequestDataCollector::default();

    request.with_mut(|r| {
        r.attributes_mut().set("_redirected", Value::Bool(true));
        let mut cookies = PhpArray::new();
        cookies.insert("sf_redirect", s("{\"method\": \"POST\"}"));
        r.cookies_mut().add(cookies).unwrap();
    });

    collect(&mut c, &request, &mut response);
    c.late_collect();

    let redirect = value(&c.get_redirect());
    let method = match &redirect {
        Value::Array(a) => a.get(&Key::from("method")).map(text),
        _ => None,
    };
    let cookie = cookie_by_name(&response, "sf_redirect");

    assert_eq!(
        (Some(PhpString::from("POST")), None),
        (method, cookie.value().cloned())
    );
}

/// `testStatelessCheck`: the main request, a stateless main request and
/// an empty request stack.
#[rstest]
#[case::main_request(true, false, false)]
#[case::stateless_main_request(true, true, true)]
#[case::no_main_request(false, false, false)]
fn testStatelessCheck(
    mut response: Response,
    #[case] pushed: bool,
    #[case] stateless: bool,
    #[case] expected: bool,
) {
    let request_stack = RequestStack::default();
    let request = create_request(name_foo());
    if stateless {
        request.with_mut(|r| r.attributes_mut().set("_stateless", Value::Bool(true)));
    }
    if pushed {
        request_stack.push(request.clone());
    }

    let mut collector = RequestDataCollector::new(Some(request_stack));
    collect(&mut collector, &request, &mut response);
    collector.late_collect();

    assert_eq!(expected, collector.get_stateless_check());
}

#[rstest]
fn testItHidesPassword(mut response: Response) {
    let mut c = RequestDataCollector::default();

    let mut parameters = PhpArray::new();
    parameters.insert("_password", s(" _password@123"));
    let request = Handle::new(
        Request::create_with(
            "http://test.com/login",
            Create {
                method: Some(PhpString::from("POST")),
                parameters,
                content: Content::String(PhpString::from("_password=%20_password%40123")),
                ..Create::default()
            },
        )
        .unwrap(),
    );

    collect(&mut c, &request, &mut response);
    c.late_collect();

    assert_eq!(
        (
            PhpString::from("******"),
            PhpString::from("_password=******")
        ),
        (
            text(&c.get_request_request().get("_password", Value::Null)),
            text(&c.get_content()),
        )
    );
}

#[rstest]
#[case::text_csv("text/csv", false)]
#[case::application_json("application/json", true)]
#[case::application_json_upper("application/JSON", true)]
#[case::application_hal_json("application/hal+json", true)]
#[case::application_xml_json("application/xml+json", true)]
#[case::json_charset("application/json; charset=utf-8", true)]
#[case::problem_json_charset("application/problem+json;charset=UTF-8", true)]
#[case::vendor_json("application/vnd.api+json", true)]
#[case::merge_patch_json("application/merge-patch+json", true)]
#[case::application_xml("application/xml", false)]
#[case::jsonp("application/jsonp", false)]
#[case::json_seq("application/json-seq", false)]
#[case::empty("", false)]
fn testIsJson(
    request: RequestHandle,
    mut response: Response,
    #[case] content_type: &str,
    #[case] expected: bool,
) {
    request.with_mut(|r| {
        r.headers_mut()
            .set(b"Content-Type", content_type, true)
            .unwrap();
    });

    let mut c = RequestDataCollector::default();
    collect(&mut c, &request, &mut response);

    assert_eq!(expected, c.is_json_request());
}

#[rstest]
fn testIsJsonWithoutContentType(mut response: Response) {
    let request = Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            content: Content::from("{\"foo\": \"bar\"}"),
            ..Create::default()
        },
    )
    .unwrap();
    let request = Handle::new(request);
    request.with_mut(|r| r.headers_mut().remove("Content-Type"));

    let mut c = RequestDataCollector::default();
    collect(&mut c, &request, &mut response);

    let before = c.is_json_request();
    c.late_collect();

    assert_eq!((false, false), (before, c.is_json_request()));
}

#[rstest]
#[case::null("null", Some("null"))]
#[case::object("{ \"foo\": \"bar\" }", Some("{\n    \"foo\": \"bar\"\n}"))]
#[case::invalid("{ \"abc\" }", None)]
#[case::empty("", None)]
fn testGetPrettyJsonValidity(
    mut response: Response,
    #[case] content: &str,
    #[case] expected: Option<&str>,
) {
    let request = post("/", "POST", content);

    let mut c = RequestDataCollector::default();
    collect(&mut c, &request, &mut response);

    assert_eq!(expected.map(str::to_owned), c.get_pretty_json());
}

/// `Request::create($uri, $method, [], [], [], [], $content)`.
fn post(uri: &str, method: &str, content: &str) -> RequestHandle {
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from(method)),
                content: Content::String(PhpString::from(content)),
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

/// `Request::create($uri, $method, [], $cookies)`.
fn with_cookies(uri: &str, cookies: PhpArray) -> RequestHandle {
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from("GET")),
                cookies,
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

/// The curl command `collect()` computes for `request`.
fn curl(request: &RequestHandle, mut response: Response) -> String {
    let mut c = RequestDataCollector::default();
    collect(&mut c, request, &mut response);
    c.late_collect();
    c.get_curl_command().to_string_lossy().into_owned()
}

fn contains(haystack: &str, needle: &str) -> bool {
    haystack.contains(needle)
}

#[rstest]
fn testCurlCommandGet(response: Response) {
    let request = Handle::new(Request::create("http://test.com/foo?bar=baz").unwrap());

    let command = curl(&request, response);
    assert_eq!(
        (true, true, false),
        (
            command.starts_with("curl \\\n  --compressed"),
            contains(&command, "--url 'http://test.com/foo?bar=baz'"),
            contains(&command, "--request"),
        )
    );
}

#[rstest]
fn testCurlCommandPost(response: Response) {
    let request = post("http://test.com/foo", "POST", "{\"key\":\"value\"}");

    let command = curl(&request, response);
    assert_eq!(
        (true, true, true),
        (
            contains(&command, "--request POST"),
            contains(&command, "--data-raw"),
            contains(&command, "'{\"key\":\"value\"}'"),
        )
    );
}

#[rstest]
fn testCurlCommandHead(response: Response) {
    let request = post("http://test.com/foo", "HEAD", "");

    let command = curl(&request, response);
    assert_eq!(
        (true, false),
        (
            contains(&command, "--head"),
            contains(&command, "--request")
        )
    );
}

#[rstest]
fn testCurlCommandWithHeaders(response: Response) {
    let request = Handle::new(Request::create("http://test.com/foo").unwrap());
    request.with_mut(|r| {
        let headers = r.headers_mut();
        headers.set(b"Accept", "application/json", true).unwrap();
        headers
            .set(b"X-Custom-Header", "custom-value", true)
            .unwrap();
    });

    let command = curl(&request, response);
    assert_eq!(
        (true, true, false),
        (
            contains(&command, "--header 'Accept: application/json'"),
            contains(&command, "--header 'X-Custom-Header: custom-value'"),
            contains(&command, "Host:"),
        )
    );
}

#[rstest]
fn testCurlCommandWithCookies(response: Response) {
    let mut setting3 = PhpArray::new();
    setting3.insert(0, s("listItem1"));
    setting3.insert(1, s("listItem2"));
    let mut prefs = PhpArray::new();
    prefs.insert("setting1", s("value1"));
    prefs.insert("setting2", s("value2"));
    prefs.insert("setting3", Value::Array(setting3));
    let mut cookies = PhpArray::new();
    cookies.insert("session", s("abc123"));
    cookies.insert("lang", s("en"));
    cookies.insert("note", s("hello world"));
    cookies.insert("prefs", Value::Array(prefs));
    let request = with_cookies("http://test.com/foo", cookies);

    let command = curl(&request, response);
    // a cookie is not form data, so a space is "%20" and "+" stays a literal plus
    assert_eq!(
        [true; 8],
        [
            "--cookie",
            "session=abc123",
            "lang=en",
            "prefs[setting1]=value1",
            "prefs[setting2]=value2",
            "prefs[setting3][0]=listItem1",
            "prefs[setting3][1]=listItem2",
            "note=hello%20world",
        ]
        .map(|needle| contains(&command, needle))
    );
}

#[rstest]
fn testCurlCommandEscapesArgumentsForAPosixShell(response: Response) {
    let request = post("http://test.com/foo", "POST", "it's `id` $(id) & echo");
    request.with_mut(|r| {
        let headers = r.headers_mut();
        headers
            .set(b"X-Shell", "a`id`b $(id) & echo", true)
            .unwrap();
        headers
            .set(b"X-Binary", PhpString::from(b"a\xffb".as_slice()), true)
            .unwrap();
    });

    let mut c = RequestDataCollector::default();
    let mut response = response;
    collect(&mut c, &request, &mut response);
    c.late_collect();
    let command = c.get_curl_command();
    let has = |needle: &[u8]| {
        command
            .as_bytes()
            .windows(needle.len())
            .any(|w| w == needle)
    };

    assert_eq!(
        (true, true, true),
        (
            has(b"--header 'X-Shell: a`id`b $(id) & echo'"),
            has(b"--header 'X-Binary: a\xffb'"),
            has(b"--data-raw 'it'\\''s `id` $(id) & echo'"),
        )
    );
}

#[rstest]
fn testCurlCommandWithCookieHoldingAnEmptyArray(response: Response) {
    let mut cookies = PhpArray::new();
    cookies.insert("prefs", Value::Array(PhpArray::new()));
    let request = with_cookies("http://test.com/foo", cookies);

    assert!(!contains(&curl(&request, response), "--cookie"));
}

#[rstest]
fn testCurlCommandPutWithBody(response: Response) {
    let request = post("http://test.com/resource/1", "PUT", "updated data");

    let command = curl(&request, response);
    assert_eq!(
        (true, true),
        (
            contains(&command, "--request PUT"),
            contains(&command, "--data-raw")
        )
    );
}

#[rstest]
fn testCurlCommandDoesNotDuplicateQueryString(response: Response) {
    let request = Handle::new(Request::create("http://test.com/path?foo=bar&baz=qux").unwrap());

    let command = curl(&request, response);
    assert_eq!(
        (1, 1),
        (
            command.matches("foo=bar").count(),
            command.matches("baz=qux").count()
        )
    );
}

#[rstest]
fn testCurlCommandGetWithNoBody(response: Response) {
    let request = post("http://test.com/foo", "GET", "");

    assert!(!contains(&curl(&request, response), "--data-raw"));
}

#[rstest]
fn testCurlCommandHidesPassword(response: Response) {
    let mut parameters = PhpArray::new();
    parameters.insert("_password", s(" _password@123"));
    let request = Handle::new(
        Request::create_with(
            "http://test.com/login",
            Create {
                method: Some(PhpString::from("POST")),
                parameters,
                content: Content::String(PhpString::from("_password=%20_password%40123")),
                ..Create::default()
            },
        )
        .unwrap(),
    );

    assert!(contains(
        &curl(&request, response),
        "--data-raw '_password=******'"
    ));
}

#[rstest]
fn testCurlCommandIsComputedForTheRequestOfEachProfile(mut response: Response) {
    let mut c = RequestDataCollector::default();
    let sub_request = Handle::new(Request::create("http://test.com/sub").unwrap());
    collect(&mut c, &sub_request, &mut response);
    let mut sub_request_collector = c.clone();
    let main_request = Handle::new(Request::create("http://test.com/main").unwrap());
    collect(&mut c, &main_request, &mut response);

    sub_request_collector.late_collect();
    c.late_collect();

    let command = |c: &RequestDataCollector| c.get_curl_command().to_string_lossy().into_owned();
    assert!(contains(
        &command(&sub_request_collector),
        "--url 'http://test.com/sub'"
    ));
    assert!(contains(&command(&c), "--url 'http://test.com/main'"));
}

/// `serialize($c)`, without the class.
fn serialized(c: &RequestDataCollector) -> String {
    String::from_utf8_lossy(&serialize(&Value::Array(
        php2rs_rustfony_http_kernel::profiler::ProfiledCollector::serialize(c),
    )))
    .into_owned()
}

/// `unserialize(serialize($c))`.
fn restored(c: &RequestDataCollector) -> RequestDataCollector {
    let mut restored = RequestDataCollector::default();
    restored
        .base
        .unserialize(&php2rs_rustfony_http_kernel::profiler::ProfiledCollector::serialize(c));
    restored
}

#[rstest]
fn testCurlCommandDoesNotDuplicateStoredBody(mut response: Response) {
    let body = "unique-request-body";
    let request = post("http://test.com/", "POST", body);
    let mut c = RequestDataCollector::default();
    collect(&mut c, &request, &mut response);
    assert_eq!(PhpString::default(), c.get_curl_command());
    c.late_collect();

    let data = serialized(&c);
    assert_eq!(1, data.matches(body).count());

    let restored = restored(&c);
    assert_eq!(PhpString::from(body), text(&restored.get_content()));
    assert_eq!(c.get_curl_command(), restored.get_curl_command());
    assert!(
        restored
            .get_curl_command()
            .to_string_lossy()
            .ends_with("--data-raw 'unique-request-body'")
    );
    assert_eq!(data, serialized(&c));
    assert_eq!(data, serialized(&restored));
}

#[test]
fn testCurlCommandFromExistingProfile() {
    let command = "curl --request POST --data-raw 'existing-body'";
    let mut data = PhpArray::new();
    data.insert("method", s("POST"));
    data.insert("content", s("existing-body"));
    data.insert("curlCommand", s(command));
    let mut properties = PhpArray::new();
    properties.insert("data", Value::Array(data));
    let mut c = RequestDataCollector::default();
    c.base.unserialize(&properties);

    assert_eq!(PhpString::from(command), c.get_curl_command());
}

#[rstest]
fn testCurlCommandBodyAfterSerialization(
    mut response: Response,
    #[values("GET", "HEAD", "POST", "PUT", "PATCH", "DELETE")] method: &str,
    #[values("", "0", "a'b\ntext")] body: &str,
) {
    let has_body = !["", "0"].contains(&body) && !["GET", "HEAD"].contains(&method);
    let mut c = RequestDataCollector::default();
    collect(
        &mut c,
        &post("http://test.com/", method, body),
        &mut response,
    );
    c.late_collect();
    let command = c.get_curl_command();
    let c = restored(&c);

    assert_eq!(command, c.get_curl_command());
    assert_eq!(has_body, contains(&command.to_string_lossy(), "--data-raw"));
}

#[test]
fn testCurlCommandIsEmptyStringWhenNotCollected() {
    let c = RequestDataCollector::default();
    assert_eq!(PhpString::default(), c.get_curl_command());
}

/// `$this->createStub(ProfilerStorageInterface::class)`.
struct EmptyStorage;

impl ProfilerStorageInterface for EmptyStorage {
    fn class(&self) -> &'static str {
        "ProfilerStorageInterface"
    }

    fn find(&self, _: &Find<'_>) -> Result<Vec<PhpArray>, Throwable> {
        Ok(Vec::new())
    }

    fn read(&self, _: &str) -> Result<Option<ProfileRef>, Throwable> {
        Ok(None)
    }

    fn write(&self, _: &ProfileRef) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn purge(&self) {}
}

/// `createRequestWithSession()`.
fn request_with_session() -> RequestHandle {
    let request = create_request(name_foo());
    request.with_mut(|r| {
        r.attributes_mut().set("_controller", s("Foo::bar"));
        r.set_session(Arc::new(session()));
        r.get_session().unwrap().start().unwrap();
    });
    request
}

#[rstest]
fn testItDoesNotCreateTheSessionOfARequestThatDoesNotUseIt(
    request: RequestHandle,
    response: Response,
) {
    request.with_mut(|r| r.set_session_factory(Arc::new(|_| Ok(Some(Arc::new(session()))))));

    let event = ResponseEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        Handle::new(response),
        None,
    );
    RequestDataCollector::default().on_kernel_response(&event);

    assert!(!request.with(|r| r.has_session(true)));
}

#[test]
fn testItCollectsTheSessionSavedBeforeTheProfiler() {
    let request_collector = collector(Box::new(RequestDataCollector::default()));
    let mut profiler = Profiler::new(Arc::new(EmptyStorage), None, true);
    profiler.add(request_collector.clone());

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            KernelEvents::RESPONSE,
            Listener::closure({
                let request_collector = request_collector.clone();
                move |event, _, _| {
                    let event = event.downcast_mut::<ResponseEvent>().unwrap();
                    request_collector
                        .lock()
                        .unwrap()
                        .as_any_mut()
                        .downcast_mut::<RequestDataCollector>()
                        .unwrap()
                        .on_kernel_response(event);
                    Ok(())
                }
            }),
            -999,
        )
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(SessionListener::new(None, false, PhpArray::new())))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(ProfilerListener::new(
            Arc::new(Mutex::new(profiler)),
            RequestStack::default(),
            None,
            false,
            false,
            None,
        )))
        .unwrap();
    dispatcher
        .add_listener(
            KernelEvents::RESPONSE,
            Listener::closure(|event, _, _| {
                let event = event.downcast_mut::<ResponseEvent>().unwrap();
                event
                    .get_request()
                    .with_mut(|r| {
                        let session = r.get_session().unwrap();
                        let session = session.as_session().unwrap();
                        session.get_flash_bag().unwrap().add("notice", s("baz"))
                    })
                    .unwrap();
                Ok(())
            }),
            -998,
        )
        .unwrap();

    let request = request_with_session();
    request.with_mut(|r| r.get_session().unwrap().set("foo", s("bar")).unwrap());

    let mut event = ResponseEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        Handle::new(response()),
        None,
    );
    dispatcher
        .dispatch(&mut event, Some(KernelEvents::RESPONSE))
        .unwrap();

    let mut guard = request_collector.lock().unwrap();
    let c = guard
        .as_any_mut()
        .downcast_mut::<RequestDataCollector>()
        .unwrap();
    c.late_collect();

    assert!(!request.with_mut(|r| r.get_session().unwrap().is_started()));
    let part = |value: Value, key: &str| {
        let value = loose(&value);
        value
            .as_array()
            .and_then(|a| a.get(&Key::from(key)).cloned())
    };
    assert_eq!(Some(s("bar")), part(c.get_session_attributes(), "foo"));
    assert_eq!(
        Some(Value::Array(PhpArray::list([s("baz")]))),
        part(c.get_flashes(), "notice")
    );
    assert!(part(c.get_session_metadata(), "Created").is_some());
}

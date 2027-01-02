//! `RequestObject`: a request as a PHP object, as templates read it
//! (`app.request.locale`, `app.request.query.get('page')`). Not upstream's.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::iter;
use std::sync::Arc;

use php2rs_compatibility_tools::php_array;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_http_foundation::request::{Create, Request};
use php2rs_rustfony_http_foundation::request_object::{self, RequestObject};
use php2rs_rustfony_http_foundation::request_stack::RequestHandle;
use php2rs_rustfony_http_foundation::session::Session;
use php2rs_rustfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use php2rs_rustfony_http_foundation::session_object::SessionObject;
use rstest::rstest;

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    let Value::Object(object) = object else {
        panic!("not an object: {object:?}");
    };
    object
        .call_method(method, arguments)
        .expect("a method")
        .unwrap()
}

fn property(object: &Value, name: &str) -> Value {
    let Value::Object(object) = object else {
        panic!("not an object: {object:?}");
    };
    object
        .properties()
        .get(&name.into())
        .cloned()
        .expect("a property")
}

fn string(text: &str) -> Value {
    Value::String(PhpString::from(text))
}

#[test]
fn getters_read_the_shared_request() {
    let request = create("http://example.com/path?page=2");
    let object = RequestObject::value(request.clone());
    assert_eq!(call(&object, "getLocale", &[]), string("en"));
    request.with_mut(|r| r.set_locale("fr"));
    assert_eq!(call(&object, "getLocale", &[]), string("fr"));
    assert_eq!(call(&object, "getMethod", &[]), string("GET"));
    assert_eq!(call(&object, "getPathInfo", &[]), string("/path"));
    assert_eq!(call(&object, "getHost", &[]), string("example.com"));
    assert_eq!(call(&object, "getQueryString", &[]), string("page=2"));
    assert_eq!(call(&object, "isXmlHttpRequest", &[]), Value::Bool(false));
    assert!(
        RequestObject::handle(&object)
            .expect("a request")
            .same(&request)
    );
}

#[test]
fn query_bag_get_with_default() {
    let object = RequestObject::value(create("/?loading=lazy"));
    let query = property(&object, "query");
    let Value::Object(bag) = &query else {
        panic!("not an object");
    };
    assert_eq!(bag.class(), request_object::INPUT_BAG_CLASS);
    assert_eq!(call(&query, "get", &[string("loading")]), string("lazy"));
    assert_eq!(call(&query, "get", &[string("missing")]), Value::Null);
    assert_eq!(
        call(&query, "get", &[string("missing"), string("x")]),
        string("x")
    );
    assert_eq!(call(&query, "has", &[string("loading")]), Value::Bool(true));
    assert_eq!(call(&query, "count", &[]), Value::Int(1));
}

/// `request.query.getBoolean('group')`, as the profiler's panels call it.
#[test]
fn bags_get_boolean() {
    let request = create("/?group=0&sort=true&page=x&list[]=1");
    request.with_mut(|r| r.attributes_mut().set("_stateless", Value::Bool(true)));
    let object = RequestObject::value(request);
    let query = property(&object, "query");
    let get = |arguments: &[Value]| call(&query, "getBoolean", arguments);
    assert_eq!(get(&[string("group")]), Value::Bool(false));
    assert_eq!(
        get(&[string("group"), Value::Bool(true)]),
        Value::Bool(false)
    );
    assert_eq!(get(&[string("sort")]), Value::Bool(true));
    assert_eq!(get(&[string("missing")]), Value::Bool(false));
    assert_eq!(
        get(&[string("missing"), Value::Bool(true)]),
        Value::Bool(true)
    );

    let thrown = |key: &str| {
        let bag = query.as_object().expect("an object");
        bag.call_method("getBoolean", &[string(key)])
            .expect("a method")
            .expect_err("a BadRequestException")
    };
    for (key, message) in [
        (
            "page",
            "Input value \"page\" cannot be converted to \"bool\".",
        ),
        (
            "list",
            "Input value \"list\" contains an array, but \"FILTER_REQUIRE_ARRAY\" or \"FILTER_FORCE_ARRAY\" flags were not set.",
        ),
    ] {
        let error = thrown(key);
        assert_eq!(
            error.class,
            "Symfony\\Component\\HttpFoundation\\Exception\\BadRequestException"
        );
        assert_eq!(error.message.to_string_lossy(), message);
    }

    let attributes = property(&object, "attributes");
    assert_eq!(
        call(&attributes, "getBoolean", &[string("_stateless")]),
        Value::Bool(true)
    );

    // `HeaderBag` has no `getBoolean()`.
    let headers = property(&object, "headers");
    let headers = headers.as_object().expect("an object");
    assert!(!headers.methods().contains(&"getBoolean".to_owned()));
    assert!(
        headers
            .call_method("getBoolean", &[string("host")])
            .is_none()
    );
}

#[test]
fn attributes_bag_is_a_parameter_bag() {
    let request = create("/");
    request.with_mut(|r| r.attributes_mut().set("_route", string("home")));
    let attributes = property(&RequestObject::value(request), "attributes");
    let Value::Object(bag) = &attributes else {
        panic!("not an object");
    };
    assert_eq!(bag.class(), request_object::PARAMETER_BAG_CLASS);
    assert_eq!(
        call(&attributes, "get", &[string("_route")]),
        string("home")
    );
}

/// Every method that the object names can be called: Twig takes a method
/// that is missing for an empty value and does not report it.
#[test]
fn every_method_has_an_implementation() {
    let object = RequestObject::value(create("https://example.com/path"));
    let Value::Object(request) = &object else {
        panic!("not an object");
    };
    for method in request.methods() {
        assert!(request.call_method(&method, &[]).is_some(), "{method}");
    }
    assert!(request.call_method("missing", &[]).is_none());
}

/// `{% if app.request.hasPreviousSession %}`.
#[test]
fn a_previous_session_needs_the_session_s_cookie() {
    let with_cookie = |name: &str| {
        let cookies = iter::once((name, string("id"))).collect();
        let mut request = Request::create_with(
            "/",
            Create {
                cookies,
                ..Create::default()
            },
        )
        .unwrap();
        let storage = MockArraySessionStorage::new("PHPSESSID", None);
        let session = Session::new(Arc::new(storage), None, None, None).unwrap();
        request.set_session(Arc::new(session));
        RequestObject::value(Handle::new(request))
    };
    let object = with_cookie("PHPSESSID");
    let has_previous = |object: &Value| call(object, "hasPreviousSession", &[]);
    assert_eq!(has_previous(&object), Value::Bool(true));
    assert_eq!(has_previous(&with_cookie("other")), Value::Bool(false));
    assert_eq!(call(&object, "hasSession", &[]), Value::Bool(true));
    assert!(SessionObject::session(&call(&object, "getSession", &[])).is_some());

    let without = RequestObject::value(create("/"));
    assert_eq!(has_previous(&without), Value::Bool(false));
    assert_eq!(call(&without, "hasSession", &[]), Value::Bool(false));
}

#[test]
fn methods_take_their_arguments_and_defaults() {
    let object = RequestObject::value(create("https://example.com:8443/path"));
    let html = string("text/html");
    assert_eq!(
        call(&object, "isMethod", &[string("get")]),
        Value::Bool(true)
    );
    assert_eq!(call(&object, "isSecure", &[]), Value::Bool(true));
    assert_eq!(
        call(&object, "getHttpHost", &[]),
        string("example.com:8443")
    );
    assert_eq!(call(&object, "getMimeType", &[string("html")]), html);
    assert_eq!(call(&object, "getFormat", &[html]), string("html"));
    assert_eq!(call(&object, "getRequestFormat", &[]), string("html"));
    assert_eq!(
        call(&object, "getRequestFormat", &[Value::Null]),
        Value::Null
    );
    assert_eq!(
        call(&object, "getUriForPath", &[string("/other")]),
        string("https://example.com:8443/other")
    );
}

/// `new $class($parameters)`.
fn bag(class: &str, parameters: PhpArray) -> Value {
    request_object::construct_bag(class, &[parameters.into()])
        .expect("a bag")
        .unwrap()
}

/// `$object->$name = $value`.
fn assign(object: &Value, name: &str, value: Value) -> Result<(), Thrown> {
    let object = object.as_object().expect("an object");
    object
        .set_property(name.as_bytes(), value)
        .expect("a property")
}

/// `RequestHandle` reads the bag that PHP code puts in a property, as the
/// body listener of `FOSRestBundle` does.
#[rstest]
#[case::attributes("attributes", "ParameterBag")]
#[case::attributes_from_input("attributes", "InputBag")]
#[case::request("request", "InputBag")]
#[case::query("query", "InputBag")]
#[case::cookies("cookies", "InputBag")]
#[case::server("server", "ServerBag")]
#[case::headers("headers", "HeaderBag")]
fn a_bag_can_be_assigned(#[case] name: &str, #[case] class: &str) {
    let object = RequestObject::value(create("/?a=1"));
    let class = format!("Symfony\\Component\\HttpFoundation\\{class}");
    let given = bag(&class, php_array!["b" => "2"]);
    assign(&object, name, given).unwrap();
    let assigned = property(&object, name);
    assert_eq!(call(&assigned, "get", &[string("b")]), string("2"));
    assert_eq!(call(&assigned, "count", &[]), Value::Int(1));
}

#[test]
fn an_assigned_bag_must_have_the_class_of_the_property() {
    let object = RequestObject::value(create("/"));
    let class = request_object::PARAMETER_BAG_CLASS;
    let error = assign(&object, "request", bag(class, PhpArray::new())).unwrap_err();
    assert_eq!(
        error.to_string(),
        "TypeError: Symfony\\Component\\HttpFoundation\\Request::$request::set(): Argument #1 \
         ($value) must be of type Symfony\\Component\\HttpFoundation\\InputBag, \
         Symfony\\Component\\HttpFoundation\\ParameterBag given"
    );
}

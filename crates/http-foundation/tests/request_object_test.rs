//! `RequestObject`: a request as a PHP object, as templates read it
//! (`app.request.locale`, `app.request.query.get('page')`). Not upstream's.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php_value::{Handle, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::{self, RequestObject};
use symfony_http_foundation::request_stack::RequestHandle;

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

//! `$expectedRequest == $request` after both drop `REQUEST_TIME` and
//! `REQUEST_TIME_FLOAT`, as
//! the fragment tests compare a sub-request: PHP compares every property
//! with `==` (arrays in any order); these are the ones the fragment code
//! sets (the bags, the locale and the method).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

/// The request's compared state, without `REQUEST_TIME` and
/// `REQUEST_TIME_FLOAT`.
pub fn snapshot(request: &mut Request) -> Value {
    request.server_mut().remove("REQUEST_TIME");
    request.server_mut().remove("REQUEST_TIME_FLOAT");
    let mut headers = PhpArray::new();
    for (key, values) in request.headers().all().iter() {
        let mut list = PhpArray::new();
        for value in values {
            list.push(value.clone().map_or(Value::Null, Value::String))
                .unwrap();
        }
        let values = list;
        headers.insert(key.clone(), Value::Array(values));
    }
    let mut state = PhpArray::new();
    state.insert("server", Value::Array(request.server().all().clone()));
    state.insert("headers", Value::Array(headers));
    state.insert(
        "attributes",
        Value::Array(request.attributes().all().clone()),
    );
    state.insert("query", Value::Array(request.query().all().clone()));
    state.insert("request", Value::Array(request.request().all().clone()));
    state.insert("cookies", Value::Array(request.cookies().all().clone()));
    state.insert("locale", Value::String(request.get_locale()));
    state.insert(
        "method",
        Value::String(
            request
                .get_method()
                .unwrap_or_else(|_| PhpString::default()),
        ),
    );
    Value::Array(state)
}

/// `$expectedRequest == $request`.
pub fn request_equals(expected: &RequestHandle, actual: &RequestHandle) -> bool {
    let expected = expected.with_mut(snapshot);
    let actual = actual.with_mut(snapshot);
    let equal = loose_equals(&expected, &actual);
    if !equal {
        eprintln!("expected {expected:#?}\nactual {actual:#?}");
    }
    equal
}

//! A request, its bags and the request stack as PHP objects, checked
//! against `tests/data/request_object.json`, recorded by
//! `oracle/recorders/http_foundation_request_object.php`
//! (`scripts/record.sh http-foundation-request`). Each case here makes the
//! same calls as the recorder's case of the same name.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests stop a test as a test does"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::filter::FILTER_VALIDATE_INT;
use php2rs_compatibility_tools::value::iteration::{Keys, foreach};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::ops::to_string;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{Handle, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::request_object::RequestObject;
use php2rs_rustfony_http_foundation::request_stack::RequestStack;
use php2rs_rustfony_http_foundation::request_stack_object::RequestStackObject;
use php2rs_rustfony_http_foundation::session::Session;
use php2rs_rustfony_http_foundation::session::session_interface::SessionInterface;
use php2rs_rustfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use php2rs_rustfony_http_foundation::session_object::SessionObject;
use rstest::rstest;

type Case = Result<Value, Thrown>;

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// `$object->$name`.
fn property(object: &Value, name: &str) -> Value {
    let object = object.as_object().unwrap();
    object.property(name.as_bytes()).unwrap()
}

fn request() -> Value {
    let request = Request::create("/shop/cart?page=2&sort[name]=asc&n=12ab").unwrap();
    RequestObject::value(Handle::new(request))
}

fn stack() -> Value {
    RequestStackObject::value(RequestStack::default())
}

fn list<const N: usize>(values: [Case; N]) -> Case {
    let values: Result<Vec<Value>, Thrown> = values.into_iter().collect();
    Ok(PhpArray::list(values?).into())
}

/// `count($object)`.
fn count(object: &Value) -> Case {
    object
        .as_object()
        .unwrap()
        .php_count()
        .unwrap()
        .map(Value::Int)
}

fn same(left: &Value, right: &Value) -> Value {
    left.identical(right).into()
}

fn an_attribute_that_is_set_stays() -> Case {
    let request = request();
    let attributes = || property(&request, "attributes");
    call(&attributes(), "set", &["a".into(), 1.into()])?;
    let added = php_array!["b" => 2, 7 => "seven"];
    call(&attributes(), "add", &[added.into()])?;
    call(&attributes(), "remove", &["a".into()])?;
    list([
        call(&attributes(), "all", &[]),
        call(&attributes(), "has", &["a".into()]),
        call(&attributes(), "count", &[]),
    ])
}

fn replaced_query() -> Case {
    let query = property(&request(), "query");
    call(&query, "replace", &[php_array!["x" => "1"].into()])?;
    list([
        call(&query, "all", &[]),
        call(&query, "keys", &[]),
        count(&query),
    ])
}

fn the_typed_getters() -> Case {
    let query = property(&request(), "query");
    let get = |method: &str, arguments: &[Value]| call(&query, method, arguments);
    list([
        get("getInt", &["page".into()]),
        get("getInt", &["none".into(), 5.into()]),
        get("getString", &["n".into()]),
        get("getAlpha", &["n".into()]),
        get("getAlnum", &["n".into()]),
        get("getDigits", &["n".into()]),
        get("getBoolean", &["none".into(), true.into()]),
        get("all", &["sort".into()]),
        get(
            "filter",
            &["page".into(), 0.into(), FILTER_VALIDATE_INT.into()],
        ),
        get("filter", &["none".into(), "x".into()]),
    ])
}

fn query(method: &str, arguments: &[Value]) -> Case {
    call(&property(&request(), "query"), method, arguments)
}

fn the_headers() -> Case {
    let headers = property(&request(), "headers");
    let get = |method: &str, arguments: &[Value]| call(&headers, method, arguments);
    let two = PhpArray::list(["b".into(), "c".into()]);
    get(
        "replace",
        &[php_array!["X-One" => "a", "X-Two" => two].into()],
    )?;
    get("set", &["x-two".into(), "d".into(), false.into()])?;
    get("add", &[php_array!["X-Three" => Value::Null].into()])?;
    get("addCacheControlDirective", &["max-age".into(), "60".into()])?;
    get("addCacheControlDirective", &["no-store".into()])?;
    get("removeCacheControlDirective", &["max-age".into()])?;
    list([
        get("all", &[]),
        get("all", &["X-TWO".into()]),
        get("get", &["x-one".into()]),
        get("get", &["none".into(), "default".into()]),
        get("has", &["X-Three".into()]),
        get("contains", &["x-two".into(), "c".into()]),
        get("hasCacheControlDirective", &["no-store".into()]),
        get("getCacheControlDirective", &["no-store".into()]),
        get("keys", &[]),
        count(&headers),
        to_string(&headers).map(Value::String),
    ])
}

fn a_loop_over_a_bag_has_text_keys() -> Case {
    let attributes = property(&request(), "attributes");
    let values = php_array![7 => "seven", "a" => 1];
    call(&attributes, "replace", &[values.into()])?;
    let pairs = foreach(&**attributes.as_object().unwrap(), Keys::With).unwrap()?;
    let pairs: Result<Vec<Value>, Thrown> = pairs
        .map(|pair| pair.map(|pair| PhpArray::list(<[Value; 2]>::from(pair)).into()))
        .collect();
    Ok(PhpArray::list(pairs?).into())
}

fn the_setters_of_the_request() -> Case {
    let request = request();
    call(&request, "setMethod", &["PUT".into()])?;
    call(&request, "setLocale", &["fr".into()])?;
    call(&request, "setRequestFormat", &["json".into()])?;
    list([
        call(&request, "getMethod", &[]),
        call(&request, "getLocale", &[]),
        call(&request, "getRequestFormat", &[]),
        call(
            &property(&request, "server"),
            "get",
            &["REQUEST_METHOD".into()],
        ),
    ])
}

fn a_duplicate_is_another_request() -> Case {
    let request = request();
    let attributes = property(&request, "attributes");
    call(&attributes, "set", &["a".into(), 1.into()])?;
    let duplicate = call(&request, "duplicate", &[php_array!["page" => "3"].into()])?;
    let changed = property(&duplicate, "attributes");
    call(&changed, "set", &["a".into(), 2.into()])?;
    list([
        Ok(same(&request, &duplicate)),
        call(&attributes, "get", &["a".into()]),
        call(&changed, "get", &["a".into()]),
        call(&property(&duplicate, "query"), "all", &[]),
    ])
}

fn the_stack_gives_the_same_objects() -> Case {
    let stack = stack();
    let get = |method: &str| call(&stack, method, &[]);
    let (main, sub) = (request(), request());
    let empty = list([
        get("getCurrentRequest"),
        get("getMainRequest"),
        get("getParentRequest"),
        get("pop"),
    ]);
    call(&stack, "push", std::slice::from_ref(&main))?;
    call(&stack, "push", std::slice::from_ref(&sub))?;
    list([
        empty,
        Ok(same(&get("getCurrentRequest")?, &sub)),
        Ok(same(&get("getMainRequest")?, &main)),
        Ok(same(&get("getParentRequest")?, &main)),
        Ok(same(&get("pop")?, &sub)),
        get("getParentRequest"),
    ])
}

/// A started `Session` in memory.
fn session() -> Value {
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    let session = Session::new(storage, None, None, None).unwrap();
    session.start().unwrap();
    SessionObject::value(Arc::new(session))
}

fn the_bags_of_a_session() -> Case {
    let session = session();
    let flashes = call(&session, "getBag", &["flashes".into()])?;
    call(&flashes, "add", &["notice".into(), "saved".into()])?;
    let same_bag = call(&session, "getFlashBag", &[])?;
    call(&same_bag, "add", &["notice".into(), "sent".into()])?;
    let attributes = call(&session, "getBag", &["attributes".into()])?;
    call(&attributes, "set", &["cart".into(), 7.into()])?;
    call(&session, "set", &["locale".into(), "fr".into()])?;
    let is_bag = flashes
        .as_object()
        .unwrap()
        .instance_of("Symfony\\Component\\HttpFoundation\\Session\\SessionBagInterface");
    list([
        call(&flashes, "getName", &[]),
        call(&flashes, "getStorageKey", &[]),
        call(&flashes, "peek", &["notice".into()]),
        call(&flashes, "clear", &[]),
        call(&flashes, "all", &[]),
        call(&attributes, "getName", &[]),
        call(&attributes, "getStorageKey", &[]),
        call(&attributes, "has", &["cart".into()]),
        call(&attributes, "get", &["none".into(), "default".into()]),
        call(&attributes, "all", &[]),
        call(&session, "get", &["cart".into()]),
        call(&attributes, "remove", &["cart".into()]),
        call(&attributes, "clear", &[]),
        call(&session, "all", &[]),
        Ok(is_bag.into()),
    ])
}

fn the_metadata_bag_of_a_session() -> Case {
    let bag = call(&session(), "getMetadataBag", &[])?;
    let created = call(&bag, "getCreated", &[])?;
    let before = same(&created, &call(&bag, "getLastUsed", &[])?);
    call(&bag, "stampNew", &[60.into()])?;
    call(&bag, "setName", &["meta".into()])?;
    list([
        Ok(before),
        call(&bag, "getLifetime", &[]),
        call(&bag, "getName", &[]),
        call(&bag, "getStorageKey", &[]),
        call(&bag, "clear", &[]),
    ])
}

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/request_object.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

/// The method, the URI, and the bags `query` and `request`.
fn parts(request: &Value) -> [Case; 4] {
    [
        call(request, "getMethod", &[]),
        call(request, "getUri", &[]),
        call(&property(request, "query"), "all", &[]),
        call(&property(request, "request"), "all", &[]),
    ]
}

fn a_created_request() -> Case {
    let request = RequestObject::create(&[
        "https://shop.test/cart?a=1".into(),
        "POST".into(),
        php_array!["b" => "2"].into(),
        php_array!["c" => "3"].into(),
        PhpArray::new().into(),
        php_array!["HTTP_ACCEPT" => "text/plain"].into(),
        "body".into(),
    ])?;
    let [method, uri, query, body] = parts(&request);
    list([
        method,
        uri,
        query,
        body,
        call(&property(&request, "cookies"), "get", &["c".into()]),
        call(&property(&request, "headers"), "get", &["accept".into()]),
        call(&request, "getContent", &[]),
    ])
}

fn a_created_request_with_defaults() -> Case {
    let parameters = php_array!["b" => "2"];
    let request = RequestObject::create(&["/cart".into(), "GET".into(), parameters.into()])?;
    let [method, uri, query, body] = parts(&request);
    let accepts = call(&property(&request, "headers"), "has", &["accept".into()]);
    list([method, uri, query, body, accepts])
}

/// `(string) $request`, and `$request->__toString()`.
fn the_text_of_a_request() -> Case {
    let request = RequestObject::create(&[
        "http://shop.test/cart?a=1".into(),
        "POST".into(),
        PhpArray::new().into(),
        php_array!["c" => "3"].into(),
        PhpArray::new().into(),
        PhpArray::new().into(),
        "body".into(),
    ])?;
    let text = to_string(&request).map(Value::String);
    list([text, call(&request, "__toString", &[])])
}

fn a_new_request() -> Case {
    let request = RequestObject::construct(&[
        php_array!["a" => "1"].into(),
        php_array!["b" => "2"].into(),
        php_array!["c" => "3"].into(),
        php_array!["d" => "4"].into(),
        PhpArray::new().into(),
        php_array!["HTTP_HOST" => "shop.test"].into(),
        "body".into(),
    ])?;
    let all = |bag: &str| call(&property(&request, bag), "all", &[]);
    list([
        all("query"),
        all("request"),
        all("attributes"),
        all("cookies"),
        call(&request, "getHost", &[]),
        call(&request, "getContent", &[]),
    ])
}

#[rstest]
#[case::a_created_request("a_created_request", a_created_request())]
#[case::a_created_request_with_defaults(
    "a_created_request_with_defaults",
    a_created_request_with_defaults()
)]
#[case::a_created_request_without_a_valid_uri(
    "a_created_request_without_a_valid_uri",
    RequestObject::create(&["http://[x".into()])
)]
#[case::the_text_of_a_request("the_text_of_a_request", the_text_of_a_request())]
#[case::a_new_request("a_new_request", a_new_request())]
#[case::an_attribute_that_is_set_stays(
    "an_attribute_that_is_set_stays",
    an_attribute_that_is_set_stays()
)]
#[case::replaced_query("replaced_query", replaced_query())]
#[case::the_typed_getters("the_typed_getters", the_typed_getters())]
#[case::a_number_is_no_bool("a_number_is_no_bool", query("getBoolean", &["page".into()]))]
#[case::an_array_is_no_scalar("an_array_is_no_scalar", query("get", &["sort".into()]))]
#[case::a_scalar_is_no_array("a_scalar_is_no_array", query("all", &["page".into()]))]
#[case::an_input_bag_refuses_objects(
    "an_input_bag_refuses_objects",
    query("set", &["a".into(), StdClass::object(PhpArray::new())])
)]
#[case::the_headers("the_headers", the_headers())]
#[case::a_loop_over_a_bag_has_text_keys(
    "a_loop_over_a_bag_has_text_keys",
    a_loop_over_a_bag_has_text_keys()
)]
#[case::the_setters_of_the_request("the_setters_of_the_request", the_setters_of_the_request())]
#[case::a_duplicate_is_another_request(
    "a_duplicate_is_another_request",
    a_duplicate_is_another_request()
)]
#[case::the_stack_gives_the_same_objects(
    "the_stack_gives_the_same_objects",
    the_stack_gives_the_same_objects()
)]
#[case::the_bags_of_a_session("the_bags_of_a_session", the_bags_of_a_session())]
#[case::the_metadata_bag_of_a_session(
    "the_metadata_bag_of_a_session",
    the_metadata_bag_of_a_session()
)]
#[case::an_unknown_bag_of_a_session(
    "an_unknown_bag_of_a_session",
    call(&session(), "getBag", &["none".into()])
)]
#[case::no_session("no_session", call(&stack(), "getSession", &[]))]
fn the_objects_do_what_php_does(#[case] name: &str, #[case] actual: Case) {
    let actual = match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(name));
}

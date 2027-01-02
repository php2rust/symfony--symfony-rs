//! `FlattenException` as a PHP object, checked against
//! `tests/data/flatten_exception.json`, recorded by
//! `oracle/recorders/http_kernel_flatten_exception.php`
//! (`scripts/record.sh http-kernel-flatten-exception`), and an
//! application's own `ErrorRendererInterface`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{
    PhpArray, PhpObject, PhpString, Thrown, Value, json, php_array,
};
use php2rs_rustfony_http_kernel::exception::{HttpArgs, HttpException};
use php2rs_rustfony_http_kernel::flatten_exception_object::FlattenExceptionObject;
use php2rs_rustfony_http_kernel::services::ErrorRendererObject;
use php2rs_rustfony_http_kernel::throwable_object::throwable_value;
use rstest::rstest;
use serde_json::{Value as Json, json};

fn thrown(class: &str, message: &str, code: i64) -> Thrown {
    Thrown::new(class, message, code)
}

fn exception(thrown: Thrown) -> Value {
    throwable_value(&(Arc::new(thrown) as _))
}

/// The arguments that the recorder gives to `createFromThrowable()`.
fn arguments(case: &str) -> Vec<Value> {
    match case {
        "an_exception" => vec![exception(thrown("LogicException", "first", 3))],
        "an_http_exception" => {
            let mut headers = PhpArray::new();
            headers.insert("X-Name", "value".into());
            let error = HttpException::not_found(HttpArgs {
                message: "gone".into(),
                code: 4,
                headers,
                ..HttpArgs::default()
            });
            vec![throwable_value(&(Arc::new(error) as _))]
        }
        "a_status_and_headers" => vec![
            exception(thrown("LogicException", "first", 0)),
            418.into(),
            php_array!["X-Name" => "value"].into(),
        ],
        "a_previous_exception" => {
            let mut first = thrown("LogicException", "first", 0);
            first.previous = Some(Box::new(thrown("RuntimeException", "second", 0)));
            vec![exception(first)]
        }
        "not_an_exception" => vec!["text".into()],
        _ => vec![exception(thrown("LogicException", "first", 0))],
    }
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap().unwrap()
}

fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap();
    text.to_string_lossy().into_owned()
}

/// What a method gives, in the form of the record.
fn shown(value: &Value) -> Json {
    if let Some(object) = value.as_object() {
        let read = |method| text(&call(value, method, &[]));
        let (class, message) = (read("getClass"), read("getMessage"));
        return format!("{} {class} {message}", object.class()).into();
    }
    let text = json::encode(value, 0, 512).unwrap().json.unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The calls of a case, in the form of the record.
fn replay(case: &Json) -> Json {
    let name = case["name"].as_str().unwrap();
    let mut replayed = case.clone();
    let exception = match FlattenExceptionObject::create_from_throwable(&arguments(name)) {
        Ok(exception) => exception,
        Err(error) => {
            replayed["throws"] = error.message.to_string_lossy().into();
            return replayed;
        }
    };
    for recorded in replayed["calls"].as_array_mut().unwrap() {
        let (method, given) = (recorded["method"].clone(), recorded["arguments"].clone());
        let given_text = given.to_string();
        let arguments = json::decode_assoc(given_text.as_bytes(), 512, false).unwrap();
        let arguments: Vec<Value> = arguments.as_array().unwrap().values().cloned().collect();
        let result = shown(&call(&exception, method.as_str().unwrap(), &arguments));
        *recorded = json!({"method": method, "arguments": given, "gives": result});
    }
    replayed
}

#[rstest]
#[case::an_exception("an_exception")]
#[case::an_http_exception("an_http_exception")]
#[case::a_status_and_headers("a_status_and_headers")]
#[case::a_previous_exception("a_previous_exception")]
#[case::changes("changes")]
#[case::not_an_exception("not_an_exception")]
fn an_application_uses_a_flatten_exception_as_in_php(#[case] name: &str) {
    let cases: Json = serde_json::from_str(include_str!("data/flatten_exception.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    assert_eq!(&replay(case), case);
}

/// ```php
/// class OwnRenderer implements ErrorRendererInterface {
///     public function render(\Throwable $exception): FlattenException {
///         return FlattenException::createFromThrowable($exception)->setAsString('own');
///     }
/// }
/// ```
#[derive(Debug)]
struct OwnRenderer;

impl PhpObject for OwnRenderer {
    fn class(&self) -> &'static str {
        "App\\OwnRenderer"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.ends_with("\\ErrorRendererInterface")
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "render").then(|| {
            let flat = FlattenExceptionObject::create_from_throwable(arguments)?;
            Ok(call(&flat, "setAsString", &["own".into()]))
        })
    }
}

#[test]
fn the_renderer_of_an_application_makes_the_error_page() {
    let renderer = ErrorRendererObject::of(&Value::new_object(OwnRenderer)).unwrap();
    let page = renderer
        .render(&thrown("LogicException", "first", 0))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(page.get_as_string(), PhpString::from("own"));
}

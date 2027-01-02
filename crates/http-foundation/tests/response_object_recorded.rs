//! Responses, their headers and cookies as PHP objects, checked against
//! `tests/data/response_object.json`, recorded by
//! `oracle/recorders/http_foundation_response_object.php`
//! (`scripts/record.sh http-foundation-response`). The record has the calls
//! of each case, which are made here by name.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests stop a test as a test does"
)]

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Thrown, Value, json};
use php2rs_rustfony_http_foundation::cookie_object::{self, CookieObject};
use php2rs_rustfony_http_foundation::file::{self, File};
use php2rs_rustfony_http_foundation::php::{OutputCall, with_output};
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::request_object::RequestObject;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::response_object::ResponseObject;
use php2rs_rustfony_http_foundation::streamed_response::echo;
use rstest::rstest;
use serde_json::{Value as Json, json};

thread_local! {
    /// The directory `FILES` of the record.
    static FILES: Files = Files::new();
}

/// A directory of one thread, removed at its end.
struct Files(PathBuf);

impl Files {
    fn new() -> Self {
        let thread = format!("{:?}", std::thread::current().id());
        let number = thread.replace(|c: char| !c.is_ascii_digit(), "");
        let name = format!("response-object-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// What this thread wrote since the last call.
fn written() -> String {
    with_output(|output| {
        let echoed = output.calls.drain(..).filter_map(|call| match call {
            OutputCall::Echo(text) => Some(text.to_string_lossy().into_owned()),
            _ => None,
        });
        echoed.collect()
    })
}

/// A file of 2020-01-01 in the directory `FILES` of the record.
fn file_named(name: &str, content: &str) -> Value {
    let path = FILES.with(|files| files.0.join(name));
    std::fs::write(&path, content).unwrap();
    let date = UNIX_EPOCH + Duration::from_hours(438_288);
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(date).unwrap();
    path.to_str().unwrap().into()
}

/// A closure that writes a text or throws an exception with it.
fn closure(kind: &str, text: &str) -> Value {
    let text = text.to_owned();
    if kind == "throws" {
        let error = Thrown::new("LogicException", text, 0);
        return Closure::throwing_object(move |_| Err(error.clone()));
    }
    Closure::object(move |_| {
        echo(text.as_str());
        Value::Null
    })
}

/// `text` with the name that the record has for the directory.
fn without_directory(text: &str) -> String {
    FILES.with(|files| text.replace(files.path(), "FILES"))
}

/// `new $class(...$arguments)`.
fn construct(class: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let date = || {
        let text = arguments[0].to_php_string().unwrap();
        DateTimeImmutable::new(&text.to_string_lossy(), Some(&DateTimeZone::utc())).unwrap()
    };
    match class {
        cookie_object::CLASS => CookieObject::construct(arguments),
        file::CLASS => {
            let path = arguments[0].to_php_string().unwrap();
            let file = File::new(path.as_bytes(), true).unwrap();
            Ok(Value::new_object(file))
        }
        "DateTime" => Ok(DateTime::object(date())),
        "DateTimeImmutable" => Ok(Value::new_object(date())),
        class => ResponseObject::construct(class, arguments).unwrap(),
    }
}

/// An argument of the record: an array that starts with `@new` or
/// `@request` is an object.
fn made(argument: &Json) -> Value {
    let object = argument.as_array().filter(|list| list.len() == 3);
    match object.map(|list| (list[0].as_str(), list)) {
        Some((Some("@new"), list)) => {
            construct(list[1].as_str().unwrap(), &all_made(&list[2])).unwrap()
        }
        Some((Some("@file"), list)) => {
            file_named(list[1].as_str().unwrap(), list[2].as_str().unwrap())
        }
        Some((Some("@closure"), list)) => {
            closure(list[1].as_str().unwrap(), list[2].as_str().unwrap())
        }
        Some((Some("@request"), list)) => {
            let mut request = Request::create(list[1].as_str().unwrap()).unwrap();
            let headers = list[2].as_object().into_iter().flatten();
            for (name, value) in headers {
                let value = value.as_str().unwrap();
                request
                    .headers_mut()
                    .set(name.as_bytes(), value, true)
                    .unwrap();
            }
            RequestObject::value(Handle::new(request))
        }
        _ => match argument {
            Json::Array(list) => PhpArray::list(list.iter().map(made)).into(),
            Json::Object(pairs) => {
                let pairs = pairs.iter();
                let pairs = pairs.map(|(key, value)| (Key::from(key.as_str()), made(value)));
                Value::Array(pairs.collect())
            }
            Json::Bool(value) => (*value).into(),
            Json::Number(value) => value.as_i64().unwrap().into(),
            Json::String(value) => {
                let directory = FILES.with(|files| files.path().to_owned());
                value.replace("FILES", &directory).into()
            }
            Json::Null => Value::Null,
        },
    }
}

fn all_made(arguments: &Json) -> Vec<Value> {
    arguments.as_array().unwrap().iter().map(made).collect()
}

/// What a call gave, in the form of the record. A closure is called.
fn shown(value: &Value, object: &Value) -> Result<Value, Thrown> {
    if let Value::Object(given) = value {
        if let Some(callback) = given.downcast_ref::<Closure>() {
            callback.call(&[])?;
            return Ok(format!("writes {}", written()).into());
        }
        if given.instance_of(file::CLASS) {
            let path = given.to_php_string().unwrap();
            let path = without_directory(&path.to_string_lossy());
            return Ok(format!("file {path}").into());
        }
    }
    Ok(shown_value(value, object))
}

fn shown_value(value: &Value, object: &Value) -> Value {
    if value.identical(object) {
        return "$this".into();
    }
    if let Some(cookie) = CookieObject::cookie(value) {
        let text = format!("cookie {}", cookie.to_php_string().to_string_lossy());
        return shown_value(&text.into(), object);
    }
    if let Some(date) = date_of(value) {
        let class = value.as_object().unwrap().class().to_owned();
        return format!("{class} {}", date.format("c")).into();
    }
    match value {
        Value::Array(all) => {
            let all = all.iter();
            let all = all.map(|(key, value)| (key.clone(), shown_value(value, object)));
            Value::Array(all.collect())
        }
        Value::String(text) => without_clock(&text.to_string_lossy()).into(),
        value => value.clone(),
    }
}

/// The time that is left to a cookie, and the date of a deleted one,
/// depend on the clock: the record has `N` for them.
fn without_clock(text: &str) -> String {
    let text = replace_after(text, "=deleted; expires=", |rest| rest.find(';'));
    replace_after(&text, "Max-Age=", |rest| {
        let digits = rest.chars().take_while(char::is_ascii_digit);
        (!rest.starts_with('0')).then(|| digits.count())
    })
}

/// `text` with `N` in the place of the part after `start`, as long as
/// `length` says.
fn replace_after(text: &str, start: &str, length: impl Fn(&str) -> Option<usize>) -> String {
    let parts = text.split_once(start);
    let parts = parts.and_then(|(before, rest)| Some((before, &rest[length(rest)?..])));
    parts.map_or_else(
        || text.to_owned(),
        |(before, after)| format!("{before}{start}N{after}"),
    )
}

fn outcome(result: Result<Value, Thrown>) -> Json {
    match result {
        Ok(value) => {
            let text = json::encode(&value, 0, 512).unwrap().json.unwrap();
            let value: Json = serde_json::from_str(&text).unwrap();
            json!({"gives": value})
        }
        Err(error) => json!({
            "throws": error.class,
            "message": without_directory(&error.message.to_string_lossy()),
        }),
    }
}

/// The calls of a case with what they give, in the form of the record.
fn replay(case: &Json) -> Json {
    let object = construct(
        case["class"].as_str().unwrap(),
        &all_made(&case["arguments"]),
    );
    let class = |object: &Value| object.as_object().unwrap().class().to_owned().into();
    let mut replayed = case.clone();
    replayed["made"] = outcome(object.as_ref().map(class).map_err(Clone::clone));
    for recorded in replayed["calls"].as_array_mut().unwrap() {
        let object = object.as_ref().unwrap();
        let on = match recorded["on"].as_str().unwrap() {
            "" => object.clone(),
            name => (object.as_object().unwrap())
                .property(name.as_bytes())
                .unwrap(),
        };
        let method = recorded["method"].as_str().unwrap();
        let arguments = all_made(&recorded["arguments"]);
        let gives = call(&on, method, &arguments).and_then(|value| shown(&value, object));
        let mut call = json!({
            "on": recorded["on"],
            "method": method,
            "arguments": recorded["arguments"],
        });
        let gives = outcome(gives);
        (call.as_object_mut().unwrap()).extend(gives.as_object().unwrap().clone());
        *recorded = call;
    }
    replayed
}

#[rstest]
#[case::an_empty_response("an_empty_response")]
#[case::a_response_with_its_setters("a_response_with_its_setters")]
#[case::the_cache_of_a_response("the_cache_of_a_response")]
#[case::the_dates_of_a_response("the_dates_of_a_response")]
#[case::the_validators_of_a_response("the_validators_of_a_response")]
#[case::wrong_options_of_the_cache("wrong_options_of_the_cache")]
#[case::a_prepared_response("a_prepared_response")]
#[case::a_status_that_does_not_exist("a_status_that_does_not_exist")]
#[case::the_headers_of_a_response("the_headers_of_a_response")]
#[case::the_cookies_of_a_response("the_cookies_of_a_response")]
#[case::a_redirect("a_redirect")]
#[case::a_permanent_redirect("a_permanent_redirect")]
#[case::a_redirect_to_nothing("a_redirect_to_nothing")]
#[case::a_redirect_with_another_status("a_redirect_with_another_status")]
#[case::a_json_response("a_json_response")]
#[case::an_empty_json_response("an_empty_json_response")]
#[case::a_json_response_of_json("a_json_response_of_json")]
#[case::a_json_response_of_no_json("a_json_response_of_no_json")]
#[case::a_response_of_a_callback("a_response_of_a_callback")]
#[case::a_response_of_chunks("a_response_of_chunks")]
#[case::a_response_of_no_chunks("a_response_of_no_chunks")]
#[case::an_empty_streamed_response("an_empty_streamed_response")]
#[case::a_streamed_response_with_a_wrong_status("a_streamed_response_with_a_wrong_status")]
#[case::a_response_of_a_file("a_response_of_a_file")]
#[case::a_response_of_a_file_object("a_response_of_a_file_object")]
#[case::a_response_of_no_file("a_response_of_no_file")]
#[case::a_cookie("a_cookie")]
#[case::a_cookie_with_defaults("a_cookie_with_defaults")]
#[case::a_cookie_without_a_name("a_cookie_without_a_name")]
fn the_objects_do_what_php_does(#[case] name: &str) {
    let cases: Json = serde_json::from_str(include_str!("data/response_object.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    assert_eq!(&replay(case), case);
}

#[test]
fn a_response_has_one_object() {
    let response = Handle::new(Response::default());
    let object = ResponseObject::value(response.clone());
    assert!(ResponseObject::value(response).identical(&object));
}

#[test]
fn a_changed_redirect_keeps_its_object() {
    let arguments = ["/".into()];
    let class = "Symfony\\Component\\HttpFoundation\\RedirectResponse";
    let object = ResponseObject::construct(class, &arguments)
        .unwrap()
        .unwrap();
    call(&object, "setTargetUrl", &["/other".into()]).unwrap();
    let response = ResponseObject::handle(&object).unwrap();
    assert!(ResponseObject::value(response).identical(&object));
}

#[rstest]
#[case::its_class("Symfony\\Component\\HttpFoundation\\RedirectResponse", true)]
#[case::its_parent("\\Symfony\\Component\\HttpFoundation\\Response", true)]
#[case::another_class("Symfony\\Component\\HttpFoundation\\JsonResponse", false)]
fn a_redirect_is_an_instance(#[case] class: &str, #[case] expected: bool) {
    let redirect = "Symfony\\Component\\HttpFoundation\\RedirectResponse";
    let object = ResponseObject::construct(redirect, &["/".into()])
        .unwrap()
        .unwrap();
    assert_eq!(object.as_object().unwrap().instance_of(class), expected);
}

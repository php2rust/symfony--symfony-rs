//! The kernel events as PHP objects, checked against
//! `tests/data/event_object.json`, recorded by
//! `oracle/recorders/http_kernel_event_object.php`
//! (`scripts/record.sh http-kernel-events`). The record has the calls of
//! each case, which a listener makes here by name.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests stop a test as a test does"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{
    Handle, PhpArray, PhpObject as _, Thrown, Value, json, php_array,
};
use php2rs_rustfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, ResponseHandle,
};
use php2rs_rustfony_http_kernel::disallow_robots_indexing_listener::DisallowRobotsIndexingListener;
use php2rs_rustfony_http_kernel::event::{
    ControllerArgumentsEvent, ExceptionEvent, FinishRequestEvent, RequestEvent, ResponseEvent,
    TerminateEvent, ViewEvent,
};
use php2rs_rustfony_http_kernel::event_object::{with_event, with_value};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_event_dispatcher::EventObject;
use symfony_event_dispatcher::dependency_injection::{CallableObject, register_event_reader};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::response_object::ResponseObject;

use crate::event_fixtures::kernel;

fn response(content: &str) -> ResponseHandle {
    Handle::new(Response::new(Some(content), 200, ResponseHeaderBag::empty()).unwrap())
}

fn redirect() -> Value {
    ResponseObject::construct(redirect_response::CLASS, &["/other".into()])
        .unwrap()
        .unwrap()
}

fn exception(class: &str, message: &str) -> Arc<Thrown> {
    Arc::new(Thrown::new(class, message, 0))
}

fn request() -> RequestHandle {
    Handle::new(Request::create("/page").unwrap())
}

fn request_event(request_type: i64) -> RequestEvent {
    RequestEvent::new(kernel(), request(), Some(request_type))
}

fn exception_event() -> ExceptionEvent {
    let first = exception("LogicException", "first");
    ExceptionEvent::new(kernel(), request(), 1, first, false, None)
}

/// The event that the recorder makes for the case.
fn event(case: &str) -> Box<dyn EventObject> {
    match case {
        "a_request_without_a_response" => Box::new(request_event(2)),
        "a_request_with_a_response" | "a_wrong_response" => Box::new(request_event(1)),
        "a_stopped_event" => Box::new(FinishRequestEvent::new(kernel(), request(), Some(1), None)),
        "a_response" => Box::new(ResponseEvent::new(
            kernel(),
            request(),
            1,
            response("first"),
            None,
        )),
        "a_view" => {
            let result = php_array!["a" => 1].into();
            Box::new(ViewEvent::new(kernel(), request(), 1, result, None))
        }
        "the_end" => Box::new(TerminateEvent::new(kernel(), request(), response("last"))),
        "the_arguments" => {
            let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
                .with_parameters([
                    Parameter::new("name").typed("string"),
                    Parameter {
                        default: Some(1.into()),
                        ..Parameter::new("page").typed("int")
                    },
                ]);
            Box::new(ControllerArgumentsEvent::with_controller(
                kernel(),
                controller,
                vec!["x".into()],
                request(),
                Some(1),
            ))
        }
        _ => Box::new(exception_event()),
    }
}

fn made(argument: &Json) -> Value {
    match argument {
        Json::String(text) if text == "@redirect" => redirect(),
        Json::String(text) if text == "@exception" => {
            let second = exception("InvalidArgumentException", "second");
            php2rs_rustfony_http_kernel::throwable_object::throwable_value(&(second as _))
        }
        argument => json::decode_assoc(argument.to_string().as_bytes(), 512, false).unwrap(),
    }
}

/// What a method gives, in the form of the record.
fn shown(value: &Value) -> Json {
    let class = |value: &Value| value.as_object().unwrap().class().to_owned();
    if let Some(response) = ResponseObject::handle(value) {
        let status = response.with(Response::get_status_code);
        return format!("{} {status}", class(value)).into();
    }
    if let Some(request) = RequestObject::handle(value) {
        let path = request.with_mut(Request::get_path_info).unwrap();
        return format!("{} {}", class(value), path.to_string_lossy()).into();
    }
    if let Some(object) = value.as_object() {
        let message = object.call_method("getMessage", &[]).unwrap().unwrap();
        let message = message.to_php_string().unwrap();
        return format!("{} {}", class(value), message.to_string_lossy()).into();
    }
    let text = json::encode(value, 0, 512).unwrap().json.unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The calls of a case by a listener, in the form of the record.
fn replay(case: &Json) -> Json {
    let mut event = event(case["name"].as_str().unwrap());
    let mut replayed = case.clone();
    let mut listener = |value: &Value| {
        let object = value.as_object().unwrap();
        replayed["class"] = object.class().into();
        for (class, is) in replayed["is"].as_object_mut().unwrap() {
            *is = object.instance_of(class).into();
        }
        for recorded in replayed["calls"].as_array_mut().unwrap() {
            let (method, given) = (recorded["method"].clone(), recorded["arguments"].clone());
            let arguments: Vec<Value> = given.as_array().unwrap().iter().map(made).collect();
            let result = object.call_method(method.as_str().unwrap(), &arguments);
            *recorded = match result.unwrap() {
                Ok(value) => json!({"method": method, "arguments": given, "gives": shown(&value)}),
                Err(error) => {
                    let message = error.message.to_string_lossy();
                    json!({"method": method, "arguments": given, "throws": message})
                }
            };
        }
        Ok(())
    };
    with_value(&mut *event, &mut listener).unwrap().unwrap();
    replayed
}

#[rstest]
#[case::a_request_without_a_response("a_request_without_a_response")]
#[case::a_request_with_a_response("a_request_with_a_response")]
#[case::a_stopped_event("a_stopped_event")]
#[case::a_wrong_response("a_wrong_response")]
#[case::a_wrong_response_of_an_exception("a_wrong_response_of_an_exception")]
#[case::a_response("a_response")]
#[case::a_view("a_view")]
#[case::an_exception("an_exception")]
#[case::the_end("the_end")]
#[case::the_arguments("the_arguments")]
fn a_listener_uses_the_event_as_in_php(#[case] name: &str) {
    let cases: Json = serde_json::from_str(include_str!("data/event_object.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    assert_eq!(&replay(case), case);
}

/// A listener of an application that calls the Symfony listener it
/// decorates: `$this->decorated->onResponse($event)`.
#[test]
fn a_listener_calls_a_symfony_listener_as_in_php() {
    register_event_reader(with_event);
    let response = response("first");
    let mut event = ResponseEvent::new(kernel(), request(), 1, response.clone(), None);
    let decorated = CallableObject::subscriber(Arc::new(DisallowRobotsIndexingListener));
    let mut replayed = json!({"name": "a_decorated_listener"});
    let mut listener = |event: &Value| {
        let call = |method| decorated.call_method(method, std::slice::from_ref(event));
        replayed["gives"] = shown(&call("onResponse").unwrap().unwrap());
        replayed["has_other_method"] = call("onKernelResponse").is_some().into();
        Ok(())
    };
    with_value(&mut event, &mut listener).unwrap().unwrap();
    replayed["header"] = response
        .with(|response| response.headers().get("X-Robots-Tag", None))
        .map(|header| header.to_string_lossy().into_owned())
        .into();
    let cases: Json = serde_json::from_str(include_str!("data/event_object.json")).unwrap();
    assert_eq!(&replayed, cases.as_array().unwrap().last().unwrap());
}

/// Calls `method` of the value of `event` as a listener does.
fn listen(event: &mut dyn EventObject, method: &str, arguments: &[Value]) {
    let mut listener = |value: &Value| {
        let object = value.as_object().unwrap();
        object.call_method(method, arguments).unwrap().unwrap();
        Ok(())
    };
    with_value(event, &mut listener).unwrap().unwrap();
}

#[test]
fn the_kernel_gets_the_response_of_a_listener() {
    let mut event = request_event(1);
    let response = redirect();
    listen(&mut event, "setResponse", std::slice::from_ref(&response));
    let given = ResponseObject::value(event.get_response().unwrap().clone());
    assert!(given.identical(&response));
}

#[test]
fn the_kernel_gets_the_exception_object_of_a_listener() {
    let mut event = exception_event();
    let object = Value::new_object(ApplicationError);
    listen(&mut event, "setThrowable", std::slice::from_ref(&object));
    let given =
        php2rs_rustfony_http_kernel::throwable_object::throwable_value(event.get_throwable());
    assert!(given.identical(&object));
}

#[test]
fn the_kernel_gets_the_arguments_of_a_listener() {
    let mut event = event("the_arguments");
    let arguments = PhpArray::list(["y".into()]);
    listen(&mut *event, "setArguments", &[arguments.into()]);
    let event = event.downcast_ref::<ControllerArgumentsEvent>().unwrap();
    assert_eq!(event.get_arguments(), vec![Value::from("y")]);
}

/// An exception class of an application.
#[derive(Debug)]
struct ApplicationError;

impl php2rs_compatibility_tools::value::PhpObject for ApplicationError {
    fn class(&self) -> &'static str {
        "App\\Exception\\OwnException"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["App\\Exception\\OwnException", "Exception", "Throwable"].contains(&class)
    }
}

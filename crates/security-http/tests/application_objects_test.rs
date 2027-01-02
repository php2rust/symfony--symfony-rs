//! The handlers and the entry point of an application that are PHP objects
//! ([`ApplicationObject`]). The texts of the errors are those of PHP for a
//! return value of another type.
//!
//! Upstream: none

use std::slice;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_security_http::application_objects::{
    ACCESS_DENIED_HANDLER_INTERFACE, ApplicationObject, FAILURE_HANDLER_INTERFACE,
    FIREWALL_LISTENER_INTERFACE, SUCCESS_HANDLER_INTERFACE,
};
use php2rs_rustfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use php2rs_rustfony_security_http::authorization::AccessDeniedHandlerInterface;
use php2rs_rustfony_security_http::entry_point::{
    AuthenticationEntryPointInterface, ENTRY_POINT_INTERFACE,
};
use php2rs_rustfony_security_http::firewall::FirewallListenerInterface;
use rstest::rstest;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::exception::Class;

use crate::common::{kernel, request};

/// A firewall listener of an application that redirects, or throws when it
/// has no response.
#[derive(Debug)]
struct OwnListener {
    supports: Value,
    response: Option<Value>,
}

impl PhpObject for OwnListener {
    fn class(&self) -> &'static str {
        "App\\Listener"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == FIREWALL_LISTENER_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "supports" => Some(Ok(self.supports.clone())),
            "authenticate" => match &self.response {
                Some(response) => arguments[0]
                    .as_object()?
                    .call_method("setResponse", slice::from_ref(response)),
                None => Some(Err(Thrown::new("LogicException", "no response", 0))),
            },
            "getPriority" => Some(Ok((-191).into())),
            _ => None,
        }
    }
}

fn listener(supports: Value, response: Option<Value>) -> Arc<dyn FirewallListenerInterface> {
    let value = Value::new_object(OwnListener { supports, response });
    ApplicationObject::of(&value, FIREWALL_LISTENER_INTERFACE).unwrap()
}

#[rstest]
#[case::always(Value::Bool(true), Some(true))]
#[case::never(Value::Bool(false), Some(false))]
#[case::lazily(Value::Null, None)]
fn a_listener_says_if_it_supports_the_request(
    #[case] supports: Value,
    #[case] expected: Option<bool>,
) {
    let given = listener(supports, None).supports(&request()).unwrap();
    assert_eq!(given, expected);
}

#[test]
fn the_event_gets_the_response_of_a_listener() {
    let mut event = RequestEvent::new(kernel(), request(), Some(1));
    let listener = listener(Value::Bool(true), Some(response()));
    listener.authenticate(&mut event).unwrap();
    let given = event.get_response().unwrap();
    assert_eq!(given.with(Response::get_status_code), 202);
}

#[test]
fn the_exception_of_a_listener_goes_up() {
    let mut event = RequestEvent::new(kernel(), request(), Some(1));
    let listener = listener(Value::Bool(true), None);
    let error = listener.authenticate(&mut event).unwrap_err();
    assert_eq!(error.to_string(), "LogicException: no response");
}

#[test]
fn a_listener_has_the_priority_of_its_class() {
    assert_eq!(listener(Value::Null, None).get_priority(), -191);
}

/// A class of an application with all the interfaces, whose methods give
/// one value when they get the expected classes of arguments.
#[derive(Debug)]
struct OwnHandler(Value);

impl PhpObject for OwnHandler {
    fn class(&self) -> &'static str {
        "App\\Handler"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            SUCCESS_HANDLER_INTERFACE,
            FAILURE_HANDLER_INTERFACE,
            ACCESS_DENIED_HANDLER_INTERFACE,
            ENTRY_POINT_INTERFACE,
        ]
        .contains(&class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let second = match name {
            "onAuthenticationSuccess" => {
                "Symfony\\Component\\Security\\Core\\Authentication\\Token\\TokenInterface"
            }
            "onAuthenticationFailure" | "handle" | "start" => "Throwable",
            _ => return None,
        };
        let request = "Symfony\\Component\\HttpFoundation\\Request";
        let is_given = [request, second]
            .iter()
            .zip(arguments)
            .all(|(class, given)| {
                let object = given.as_object();
                object.is_some_and(|object| object.class() == *class || object.instance_of(class))
            });
        assert!(is_given, "{name}() got {arguments:?}");
        Some(Ok(self.0.clone()))
    }
}

fn handler(gives: Value, interface: &str) -> Arc<ApplicationObject> {
    ApplicationObject::of(&Value::new_object(OwnHandler(gives)), interface).unwrap()
}

fn response() -> Value {
    let mut response = Response::default();
    response.set_status_code(202, None).unwrap();
    ResponseObject::value(Handle::new(response))
}

/// The status of the response that the method `name` gives.
fn status(name: &str, gives: Value) -> Result<Option<i64>, Throwable> {
    let request = request();
    let error = Error::new(Class::Authentication, "first");
    match name {
        "onAuthenticationSuccess" => handler(gives, SUCCESS_HANDLER_INTERFACE)
            .on_authentication_success(&request, &NullToken::new_ref())
            .map(|response| response.map(|given| given.with(Response::get_status_code))),
        "onAuthenticationFailure" => handler(gives, FAILURE_HANDLER_INTERFACE)
            .on_authentication_failure(&request, &error)
            .map(|response| Some(response.with(Response::get_status_code))),
        "handle" => handler(gives, ACCESS_DENIED_HANDLER_INTERFACE)
            .handle(&request, &error)
            .map(|response| response.as_ref().map(Response::get_status_code)),
        _ => handler(gives, ENTRY_POINT_INTERFACE)
            .start(&request, Some(&error))
            .map(|response| Some(response.get_status_code())),
    }
}

#[rstest]
#[case::success("onAuthenticationSuccess")]
#[case::failure("onAuthenticationFailure")]
#[case::access_denied("handle")]
#[case::entry_point("start")]
fn the_firewall_gets_the_response_of_the_application(#[case] method: &str) {
    assert_eq!(status(method, response()).unwrap(), Some(202));
}

#[rstest]
#[case::success("onAuthenticationSuccess")]
#[case::access_denied("handle")]
fn a_handler_can_give_no_response(#[case] method: &str) {
    assert_eq!(status(method, Value::Null).unwrap(), None);
}

#[rstest]
#[case::success("onAuthenticationSuccess", "text".into(), "?", "string")]
#[case::failure("onAuthenticationFailure", Value::Null, "", "null")]
#[case::access_denied("handle", 1.into(), "?", "int")]
#[case::entry_point("start", Value::Null, "", "null")]
fn another_value_is_an_error(
    #[case] method: &str,
    #[case] gives: Value,
    #[case] nullable: &str,
    #[case] returned: &str,
) {
    let error = status(method, gives).unwrap_err();
    let expected = format!(
        "TypeError: App\\Handler::{method}(): Return value must be of type {nullable}\
         Symfony\\Component\\HttpFoundation\\Response, {returned} returned"
    );
    assert_eq!(error.to_string(), expected);
}

#[test]
fn an_object_of_another_class_is_no_handler() {
    let value = Value::new_object(OwnHandler(Value::Null));
    assert!(ApplicationObject::of(&value, "App\\OtherInterface").is_none());
}

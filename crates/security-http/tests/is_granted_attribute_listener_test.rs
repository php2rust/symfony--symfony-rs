//! Port of `Tests/EventListener/IsGrantedAttributeListenerTest.php`.
//!
//! The fixture controllers (`IsGrantedAttributeController`,
//! `IsGrantedAttributeMethodsController`) are [`Controller`]s with the
//! parameters and attributes reflection gives each action: the class's,
//! then the method's. The tests that need an `Expression` are not ported
//! (the parity manifest keeps them pending), nor the expression cases of
//! `testAccessDeniedMessages`.
//!
//! Upstream: symfony/security-http Tests/EventListener/IsGrantedAttributeListenerTest.php

use std::sync::Arc;

use php_value::{Handle, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::event::{ControllerArgumentsEvent, ResponseEvent};
use symfony_http_kernel::exception::HttpException;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_core::authorization::voter::RoleVoter;
use symfony_security_core::authorization::{AccessDecisionManager, AuthorizationChecker};
use symfony_security_core::exception::Class;
use symfony_security_http::attribute::IsGranted;
use symfony_security_http::event_listener::IsGrantedAttributeListener;
use symfony_security_http::event_listener::is_granted_attribute_listener::CONTROLLER_ARGUMENTS_IS_GRANTED;

use crate::common::{
    MockAuthorizationChecker, kernel, request, request_with_method, security_error,
};

const ATTRIBUTE_CONTROLLER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsGrantedAttributeController";
const METHODS_CONTROLLER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsGrantedAttributeMethodsController";

/// `[new IsGrantedAttributeController(), $method]`.
fn attribute_controller(method: &str) -> Controller {
    let mut attributes = vec![IsGranted::new("ROLE_USER").object()];
    if method == "foo" {
        attributes.push(IsGranted::new("ROLE_ADMIN").object());
    }
    action(ATTRIBUTE_CONTROLLER, method, &[], attributes)
}

/// `[new IsGrantedAttributeMethodsController(), $method]`.
fn methods_controller(method: &str) -> Controller {
    let (parameters, attribute): (&[&str], Option<IsGranted>) = match method {
        "admin" => (&[], Some(IsGranted::new("ROLE_ADMIN"))),
        "withSubject" => (
            &["arg1Name", "arg2Name"],
            Some(IsGranted::new("ROLE_ADMIN").with_subject("arg2Name")),
        ),
        "withSubjectArray" => (
            &["arg1Name", "arg2Name"],
            Some(IsGranted::new("ROLE_ADMIN").with_subject(php_array!["arg1Name", "arg2Name"])),
        ),
        "withMissingSubject" => (
            &[],
            Some(IsGranted::new("ROLE_ADMIN").with_subject("non_existent")),
        ),
        "notFound" => (
            &[],
            Some(
                IsGranted::new("ROLE_ADMIN")
                    .with_message("Not found")
                    .with_status_code(404),
            ),
        ),
        "exceptionCodeInHttpException" => (
            &[],
            Some(
                IsGranted::new("ROLE_ADMIN")
                    .with_message("Exception Code Http")
                    .with_status_code(404)
                    .with_exception_code(10010),
            ),
        ),
        "exceptionCodeInAccessDeniedException" => (
            &[],
            Some(
                IsGranted::new("ROLE_ADMIN")
                    .with_message("Exception Code Access Denied")
                    .with_exception_code(10010),
            ),
        ),
        "adminWithMethodGet" => (
            &[],
            Some(IsGranted::new("ROLE_ADMIN").with_methods(["get"])),
        ),
        "adminWithMethodGetAndPost" => (
            &[],
            Some(IsGranted::new("ROLE_ADMIN").with_methods(["GET", "POST"])),
        ),
        _ => (&[], None),
    };
    action(
        METHODS_CONTROLLER,
        method,
        parameters,
        attribute.into_iter().map(IsGranted::object).collect(),
    )
}

fn action(class: &str, method: &str, parameters: &[&str], attributes: Vec<Value>) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!("{class}::{method}"))
        .with_parameters(parameters.iter().map(|name| Parameter::new(*name)))
        .with_attributes(attributes)
}

fn event(controller: Controller, arguments: Vec<Value>) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(kernel(), controller, arguments, request(), None)
}

fn strings(values: &[&str]) -> Vec<Value> {
    values.iter().map(|v| Value::from(*v)).collect()
}

#[test]
fn testAttribute() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_arguments(&event(attribute_controller("foo"), Vec::new()))
        .unwrap();
    assert_eq!(auth_checker.calls().len(), 2);

    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_arguments(&event(attribute_controller("bar"), Vec::new()))
        .unwrap();
    assert_eq!(auth_checker.calls().len(), 1);
}

#[test]
fn testNothingHappensWithNoConfig() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_arguments(&event(methods_controller("noAttribute"), Vec::new()))
        .unwrap();
    assert_eq!(auth_checker.calls().len(), 0);
}

#[test]
fn testIsGrantedCalledCorrectly() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_arguments(&event(methods_controller("admin"), Vec::new()))
        .unwrap();
    let calls = auth_checker.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.identical(&Value::from("ROLE_ADMIN")));
}

/// Checks the one call's attribute and subject.
fn assert_called_with(auth_checker: &MockAuthorizationChecker, subject: &Value) {
    let calls = auth_checker.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.identical(&Value::from("ROLE_ADMIN")));
    assert!(calls[0].1.identical(subject), "{:?}", calls[0].1);
}

#[test]
fn testIsGrantedSubjectFromArguments() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    // the subject => arg2name will eventually resolve to the 2nd argument, which has this value
    listener
        .on_kernel_controller_arguments(&event(
            methods_controller("withSubject"),
            strings(&["arg1Value", "arg2Value"]),
        ))
        .unwrap();
    assert_called_with(&auth_checker, &Value::from("arg2Value"));
}

#[test]
fn testIsGrantedSubjectFromArgumentsWithArray() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_arguments(&event(
            methods_controller("withSubjectArray"),
            strings(&["arg1Value", "arg2Value"]),
        ))
        .unwrap();
    assert_called_with(
        &auth_checker,
        &Value::Array(php_array! { "arg1Name" => "arg1Value", "arg2Name" => "arg2Value" }),
    );
}

#[test]
fn testIsGrantedNullSubjectFromArguments() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_arguments(&event(
            methods_controller("withSubject"),
            vec![Value::from("arg1Value"), Value::Null],
        ))
        .unwrap();
    assert_called_with(&auth_checker, &Value::Null);
}

#[test]
fn testIsGrantedArrayWithNullValueSubjectFromArguments() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_arguments(&event(
            methods_controller("withSubjectArray"),
            vec![Value::from("arg1Value"), Value::Null],
        ))
        .unwrap();
    let mut subject = PhpArray::new();
    subject.insert("arg1Name", Value::from("arg1Value"));
    subject.insert("arg2Name", Value::Null);
    assert_called_with(&auth_checker, &Value::Array(subject));
}

#[test]
fn testExceptionWhenMissingSubjectAttribute() {
    let listener = IsGrantedAttributeListener::new(MockAuthorizationChecker::returning(false));
    let e = listener
        .on_kernel_controller_arguments(&event(
            methods_controller("withMissingSubject"),
            Vec::new(),
        ))
        .unwrap_err();
    // \RuntimeException: security-core's RuntimeException extends it
    assert!(security_error(&e).is_a("\\RuntimeException"));
}

#[rstest]
#[case::admin("admin", Value::Null, 0)]
#[case::with_subject("withSubject", Value::from("bar"), 2)]
#[case::with_subject_array(
    "withSubjectArray",
    Value::Array(php_array! { "arg1Name" => "bar", "arg2Name" => "bar" }),
    2
)]
fn testAccessDeniedMessages(
    #[case] method: &str,
    #[case] subject: Value,
    #[case] num_of_arguments: usize,
) {
    let auth_checker = Arc::new(AuthorizationChecker::new(
        Arc::new(TokenStorage::new()),
        Arc::new(AccessDecisionManager::new(
            vec![Box::new(RoleVoter::default())],
            None,
        )),
    ));
    let listener = IsGrantedAttributeListener::new(auth_checker);

    // avoid the error of the subject not being found in the request attributes
    let arguments = vec![Value::from("bar"); num_of_arguments];

    let e = listener
        .on_kernel_controller_arguments(&event(methods_controller(method), arguments))
        .unwrap_err();
    let e = security_error(&e);
    assert!(e.is_a("AccessDeniedException"));
    assert_eq!(
        e.message,
        "Access Denied. The user doesn't have ROLE_ADMIN."
    );
    let Class::AccessDenied(denied) = &e.class else {
        panic!("an AccessDeniedException");
    };
    assert_eq!(denied.attributes.len(), 1);
    assert!(denied.attributes[0].identical(&Value::from("ROLE_ADMIN")));
    assert!(denied.subject.identical(&subject));
}

/// The `HttpException` a throwable is.
fn http_exception(e: &symfony_http_kernel::exception::Throwable) -> &HttpException {
    e.downcast_ref::<HttpException>().expect("an HttpException")
}

#[test]
fn testNotFoundHttpException() {
    let listener = IsGrantedAttributeListener::new(MockAuthorizationChecker::returning(false));
    let e = listener
        .on_kernel_controller_arguments(&event(methods_controller("notFound"), Vec::new()))
        .unwrap_err();
    let e = http_exception(&e);
    assert_eq!(e.get_message().as_bytes(), b"Not found");
    assert_eq!(e.get_status_code(), 404);
}

#[test]
fn testHttpExceptionWithExceptionCode() {
    let listener = IsGrantedAttributeListener::new(MockAuthorizationChecker::returning(false));
    let e = listener
        .on_kernel_controller_arguments(&event(
            methods_controller("exceptionCodeInHttpException"),
            Vec::new(),
        ))
        .unwrap_err();
    let e = http_exception(&e);
    assert!(String::from_utf8_lossy(e.get_message().as_bytes()).contains("Exception Code"));
    assert_eq!(e.get_code(), 10010);
}

#[test]
fn testAccessDeniedExceptionWithExceptionCode() {
    let listener = IsGrantedAttributeListener::new(MockAuthorizationChecker::returning(false));
    let e = listener
        .on_kernel_controller_arguments(&event(
            methods_controller("exceptionCodeInAccessDeniedException"),
            Vec::new(),
        ))
        .unwrap_err();
    let e = security_error(&e);
    assert!(e.is_a("AccessDeniedException"));
    assert!(e.message.contains("Exception Code"));
    assert_eq!(e.code, 10010);
}

/// `adminWithMethod*` on a request of `method`: whether the checker is
/// asked (and denies, so access is denied) or not.
fn method_constraint(action: &str, method: &str) -> (usize, bool) {
    let auth_checker = MockAuthorizationChecker::returning(false);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        methods_controller(action),
        Vec::new(),
        request_with_method(method),
        None,
    );
    let result = listener.on_kernel_controller_arguments(&event);
    if let Err(e) = &result {
        assert!(security_error(e).is_a("AccessDeniedException"));
    }
    (auth_checker.calls().len(), result.is_err())
}

#[test]
fn testThrowsAccessDeniedExceptionWhenMethodMatchesStringConstraint() {
    assert_eq!(method_constraint("adminWithMethodGet", "GET"), (1, true));
}

#[test]
fn testThrowsAccessDeniedExceptionWhenMethodMatchesArrayConstraint() {
    assert_eq!(
        method_constraint("adminWithMethodGetAndPost", "POST"),
        (1, true)
    );
}

#[test]
fn testSkipsAuthorizationWhenMethodDoesNotMatchArrayConstraint() {
    assert_eq!(
        method_constraint("adminWithMethodGetAndPost", "PUT"),
        (0, false)
    );
}

#[test]
fn testSkipsAuthorizationWhenMethodDoesNotMatchStringConstraint() {
    assert_eq!(method_constraint("adminWithMethodGet", "POST"), (0, false));
}

#[test]
fn testThrowsAccessDeniedExceptionWhenHeadMethodMatchesGetConstraint() {
    assert_eq!(method_constraint("adminWithMethodGet", "HEAD"), (1, true));
}

#[test]
fn testFiltersOnlyIsGrantedAttributesUsingInstanceof() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let controller = methods_controller("admin");
    let event = event(controller.clone(), Vec::new());
    // Inject mixed attributes: one IsGranted and one unrelated object; only IsGranted should be processed
    event.set_controller(
        controller,
        Some(PhpArray::list([
            IsGranted::new("ROLE_ADMIN").object(),
            Value::new_object(php_value::object::StdClass::default()),
        ])),
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener.on_kernel_controller_arguments(&event).unwrap();
    let calls = auth_checker.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.identical(&Value::from("ROLE_ADMIN")));
}

#[test]
fn testSupportsSubclassOfIsGrantedViaInstanceof() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let controller = methods_controller("admin");
    let event = event(controller.clone(), Vec::new());
    let custom = IsGranted::new("ROLE_ADMIN").with_class("IsGranted@anonymous");
    // Inject subclass instance; instanceof IsGranted should match
    event.set_controller(controller, Some(PhpArray::list([custom.object()])));

    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener.on_kernel_controller_arguments(&event).unwrap();
    let calls = auth_checker.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.identical(&Value::from("ROLE_ADMIN")));
}

#[test]
fn testonKernelControllerAttributeDelegatesControllerArgumentsEvent() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let event = event(attribute_controller("foo"), Vec::new());

    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    for role in ["ROLE_ADMIN", "ROLE_USER"] {
        listener
            .on_kernel_controller_attribute(&ControllerAttributeEvent::new(
                IsGranted::new(role).object(),
                AttributeKernelEvent::ControllerArguments(event.clone()),
            ))
            .unwrap();
    }
    assert_eq!(auth_checker.calls().len(), 2);
}

#[test]
fn testonKernelControllerAttributeIgnoresResponseEvent() {
    let auth_checker = MockAuthorizationChecker::returning(true);
    let event = ResponseEvent::new(
        kernel(),
        request(),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        Handle::new(Response::default()),
        None,
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener
        .on_kernel_controller_attribute(&ControllerAttributeEvent::new(
            IsGranted::new("ROLE_ADMIN").object(),
            AttributeKernelEvent::Response(event),
        ))
        .unwrap();
    assert_eq!(auth_checker.calls().len(), 0);
}

#[test]
fn subscribed_event_is_the_is_granted_attribute_event() {
    assert_eq!(
        CONTROLLER_ARGUMENTS_IS_GRANTED,
        format!(
            "{}.{}",
            symfony_http_kernel::http_kernel::KernelEvents::CONTROLLER_ARGUMENTS,
            symfony_security_http::attribute::is_granted::IS_GRANTED
        )
    );
}

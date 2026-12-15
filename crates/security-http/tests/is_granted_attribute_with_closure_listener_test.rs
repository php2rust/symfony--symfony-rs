//! Port of `Tests/EventListener/IsGrantedAttributeWithClosureListenerTest.php`.
//!
//! The fixture controllers (`IsGrantedAttributeWithClosureController`,
//! `IsGrantedAttributeMethodsWithClosureController`) are [`Controller`]s
//! with the parameters and attributes reflection gives each action; their
//! `#[IsGranted]` closures are `\Closure` objects. The mocked
//! authorization checkers do not call the attribute closures.
//! `testAccessDeniedMessages` is not ported: its messages name each
//! closure by its PHP file line (`{closure:...::admin():23}`), which a
//! Rust closure does not have.
//!
//! Upstream: symfony/security-http Tests/EventListener/IsGrantedAttributeWithClosureListenerTest.php

use php_value::object::Closure;
use php_value::{Key, Value, php_array};
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::event::ControllerArgumentsEvent;
use symfony_http_kernel::exception::{HttpException, Throwable};
use symfony_security_http::attribute::IsGranted;
use symfony_security_http::event_listener::IsGrantedAttributeListener;

use crate::common::{MockAuthorizationChecker, kernel, request, security_error};

const WITH_CLOSURE_CONTROLLER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsGrantedAttributeWithClosureController";
const METHODS_WITH_CLOSURE_CONTROLLER: &str = "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsGrantedAttributeMethodsWithClosureController";

/// `static function (IsGrantedContext $context) { return
/// $context->isGranted($role); }`: the mocked checkers never call it.
fn is_granted_closure() -> Value {
    Closure::object(|_| Value::Bool(false))
}

fn action(class: &str, method: &str, parameters: &[&str], attributes: Vec<Value>) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!("{class}::{method}"))
        .with_parameters(parameters.iter().map(|name| Parameter::new(*name)))
        .with_attributes(attributes)
}

/// `[new IsGrantedAttributeWithClosureController(), $method]`: the
/// class's attribute, then `foo()`'s.
fn with_closure_controller(method: &str) -> Controller {
    let mut attributes = vec![IsGranted::new(is_granted_closure()).object()];
    if method == "foo" {
        attributes.push(IsGranted::new(is_granted_closure()).object());
    }
    action(WITH_CLOSURE_CONTROLLER, method, &[], attributes)
}

/// `$args[$name]` of the arguments a subject closure gets.
fn arg(args: &[Value], name: &str) -> Value {
    match args.first() {
        Some(Value::Array(arguments)) => arguments
            .get(&Key::from(name))
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `[new IsGrantedAttributeMethodsWithClosureController(), $method]`.
fn methods_controller(method: &str) -> Controller {
    let (parameters, attribute): (&[&str], Option<IsGranted>) = match method {
        "admin" => (&[], Some(IsGranted::new(is_granted_closure()))),
        "withSubject" => (
            &["arg1Name", "arg2Name"],
            Some(IsGranted::new(is_granted_closure()).with_subject("arg2Name")),
        ),
        "withSubjectArray" => (
            &["arg1Name", "arg2Name"],
            Some(
                IsGranted::new(is_granted_closure())
                    .with_subject(php_array!["arg1Name", "arg2Name"]),
            ),
        ),
        "withMissingSubject" => (
            &[],
            Some(IsGranted::new(is_granted_closure()).with_subject("non_existent")),
        ),
        "notFound" => (
            &[],
            Some(
                IsGranted::new(is_granted_closure())
                    .with_message("Not found")
                    .with_status_code(404),
            ),
        ),
        "exceptionCodeInHttpException" => (
            &[],
            Some(
                IsGranted::new(is_granted_closure())
                    .with_message("Exception Code Http")
                    .with_status_code(404)
                    .with_exception_code(10010),
            ),
        ),
        "exceptionCodeInAccessDeniedException" => (
            &[],
            Some(
                IsGranted::new(is_granted_closure())
                    .with_message("Exception Code Access Denied")
                    .with_exception_code(10010),
            ),
        ),
        "withClosureAsSubject" => (
            &["post"],
            Some(
                IsGranted::new(is_granted_closure())
                    .with_subject(Closure::object(|args| arg(args, "post"))),
            ),
        ),
        "withNestArgsInSubject" => (
            &["post", "arg2Name"],
            Some(
                IsGranted::new(is_granted_closure()).with_subject(Closure::object(|args| {
                    Value::Array(php_array!["author" => arg(args, "post"), "alias" => "bar"])
                })),
            ),
        ),
        _ => (&[], None),
    };
    action(
        METHODS_WITH_CLOSURE_CONTROLLER,
        method,
        parameters,
        attribute.into_iter().map(IsGranted::object).collect(),
    )
}

fn event(controller: Controller, arguments: Vec<Value>) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(kernel(), controller, arguments, request(), None)
}

fn strings(values: &[&str]) -> Vec<Value> {
    values.iter().map(|v| Value::from(*v)).collect()
}

fn is_closure(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.downcast_ref::<Closure>().is_some())
}

/// The one `isGranted($closure, $subject)` call of a checker.
fn assert_called_with(auth_checker: &MockAuthorizationChecker, subject: &Value) {
    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert!(is_closure(&calls[0].0));
    assert!(calls[0].1.identical(subject), "{:?}", calls[0].1);
}

/// Runs the listener with a checker that answers `granted`.
fn run(
    granted: bool,
    controller: Controller,
    arguments: Vec<Value>,
) -> (
    std::sync::Arc<MockAuthorizationChecker>,
    Result<(), Throwable>,
) {
    let auth_checker = MockAuthorizationChecker::returning(granted);
    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    let result = listener.on_kernel_controller_arguments(&event(controller, arguments));
    (auth_checker, result)
}

#[test]
fn testAttribute() {
    let (auth_checker, result) = run(true, with_closure_controller("foo"), Vec::new());
    result.unwrap();
    assert_eq!(2, auth_checker.calls().len());

    let (auth_checker, result) = run(true, with_closure_controller("bar"), Vec::new());
    result.unwrap();
    assert_eq!(1, auth_checker.calls().len());
}

#[test]
fn testNothingHappensWithNoConfig() {
    let (auth_checker, result) = run(true, methods_controller("noAttribute"), Vec::new());
    result.unwrap();
    assert_eq!(0, auth_checker.calls().len());
}

#[test]
fn testIsGrantedCalledCorrectly() {
    let (auth_checker, result) = run(true, methods_controller("admin"), Vec::new());
    result.unwrap();
    assert_called_with(&auth_checker, &Value::Null);
}

#[test]
fn testIsGrantedSubjectFromArguments() {
    let (auth_checker, result) = run(
        true,
        methods_controller("withSubject"),
        strings(&["arg1Value", "arg2Value"]),
    );
    result.unwrap();
    // the subject => arg2name will eventually resolve to the 2nd argument, which has this value
    assert_called_with(&auth_checker, &Value::from("arg2Value"));
}

#[test]
fn testIsGrantedSubjectFromArgumentsWithArray() {
    let (auth_checker, result) = run(
        true,
        methods_controller("withSubjectArray"),
        strings(&["arg1Value", "arg2Value"]),
    );
    result.unwrap();
    assert_called_with(
        &auth_checker,
        &Value::Array(php_array!["arg1Name" => "arg1Value", "arg2Name" => "arg2Value"]),
    );
}

#[test]
fn testIsGrantedNullSubjectFromArguments() {
    let (auth_checker, result) = run(
        true,
        methods_controller("withSubject"),
        vec![Value::from("arg1Value"), Value::Null],
    );
    result.unwrap();
    assert_called_with(&auth_checker, &Value::Null);
}

#[test]
fn testIsGrantedArrayWithNullValueSubjectFromArguments() {
    let (auth_checker, result) = run(
        true,
        methods_controller("withSubjectArray"),
        vec![Value::from("arg1Value"), Value::Null],
    );
    result.unwrap();
    assert_called_with(
        &auth_checker,
        &Value::Array(php_array!["arg1Name" => "arg1Value", "arg2Name" => Value::Null]),
    );
}

#[test]
fn testExceptionWhenMissingSubjectAttribute() {
    let (_, result) = run(true, methods_controller("withMissingSubject"), Vec::new());
    let Err(e) = result else {
        panic!("a RuntimeException");
    };
    assert!(security_error(&e).is_a("\\RuntimeException"));
}

/// The `HttpException` a throwable is.
fn http_exception(e: &Throwable) -> &HttpException {
    e.downcast_ref::<HttpException>().expect("an HttpException")
}

#[test]
fn testNotFoundHttpException() {
    let (_, result) = run(false, methods_controller("notFound"), Vec::new());
    let Err(e) = result else {
        panic!("an HttpException");
    };
    assert_eq!(b"Not found", http_exception(&e).get_message().as_bytes());
}

#[test]
fn testIsGrantedWithClosureAsSubject() {
    let (auth_checker, result) = run(
        true,
        methods_controller("withClosureAsSubject"),
        strings(&["postVal"]),
    );
    result.unwrap();
    assert_called_with(&auth_checker, &Value::from("postVal"));
}

#[test]
fn testIsGrantedWithNestedExpressionInSubject() {
    let (auth_checker, result) = run(
        true,
        methods_controller("withNestArgsInSubject"),
        strings(&["postVal", "bar"]),
    );
    result.unwrap();
    assert_called_with(
        &auth_checker,
        &Value::Array(php_array!["author" => "postVal", "alias" => "bar"]),
    );
}

#[test]
fn testHttpExceptionWithExceptionCode() {
    let (_, result) = run(
        false,
        methods_controller("exceptionCodeInHttpException"),
        Vec::new(),
    );
    let Err(e) = result else {
        panic!("an HttpException");
    };
    let e = http_exception(&e);
    assert!(e.get_message().to_string_lossy().contains("Exception Code"));
    assert_eq!(10010, e.get_code());
}

#[test]
fn testAccessDeniedExceptionWithExceptionCode() {
    let (_, result) = run(
        false,
        methods_controller("exceptionCodeInAccessDeniedException"),
        Vec::new(),
    );
    let Err(e) = result else {
        panic!("an AccessDeniedException");
    };
    let e = security_error(&e);
    assert!(e.is_a("AccessDeniedException"));
    assert!(e.message.contains("Exception Code"));
    assert_eq!(10010, e.code);
}

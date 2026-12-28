//! Port of `Tests/EventListener/IsGrantedAttributeWithClosureListenerTest.php`.
//!
//! The fixture controllers (`IsGrantedAttributeWithClosureController`,
//! `IsGrantedAttributeMethodsWithClosureController`) are [`Controller`]s
//! with the parameters and attributes reflection gives each action; their
//! `#[IsGranted]` closures are `\Closure` objects, each declared with the
//! name reflection gives it (`{closure:...::admin():23}`, its line in the
//! fixture file) by `set_closure_name`. The mocked authorization checkers
//! do not call the attribute closures; `testAccessDeniedMessages` runs
//! them with a real `ClosureVoter`.
//!
//! Upstream: symfony/security-http Tests/EventListener/IsGrantedAttributeWithClosureListenerTest.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, Value, php_array};
use php2rs_rustfony_security_http::attribute::{IsGranted, IsGrantedContext};
use php2rs_rustfony_security_http::event_listener::IsGrantedAttributeListener;
use rstest::rstest;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::event::ControllerArgumentsEvent;
use symfony_http_kernel::exception::{HttpException, Throwable};
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_core::authorization::access_decision_manager::Voters;
use symfony_security_core::authorization::voter::ClosureVoter;
use symfony_security_core::authorization::voter::closure_voter::set_closure_name;
use symfony_security_core::authorization::{
    AccessDecisionManager, AuthorizationChecker, AuthorizationCheckerInterface,
};
use symfony_security_core::exception::Class;

use crate::common::{MockAuthorizationChecker, kernel, request, security_error};

const WITH_CLOSURE_CONTROLLER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsGrantedAttributeWithClosureController";
const METHODS_WITH_CLOSURE_CONTROLLER: &str = "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsGrantedAttributeMethodsWithClosureController";

/// `{closure:IsGrantedAttributeMethodsWithClosureController::$method():$line}`.
fn closure_name(method: &str, line: u32) -> String {
    format!("{{closure:{METHODS_WITH_CLOSURE_CONTROLLER}::{method}():{line}}}")
}

/// `$context->$name` of the `IsGrantedContext` a closure gets.
fn context_property(args: &[Value], name: &str) -> Value {
    args.first()
        .and_then(Value::as_object)
        .and_then(|context| context.property(name.as_bytes()))
        .unwrap_or(Value::Null)
}

/// `static function (IsGrantedContext $context) { return
/// $context->isGranted('ROLE_ADMIN'); }`.
fn is_granted_closure() -> Value {
    Closure::object(|args| {
        args.first()
            .and_then(Value::as_object)
            .and_then(|context| context.call_method("isGranted", &[Value::from("ROLE_ADMIN")]))
            .and_then(Result::ok)
            .unwrap_or(Value::Bool(false))
    })
}

/// [`is_granted_closure`], named as the closure at `line` of `method`.
fn named_is_granted_closure(method: &str, line: u32) -> Value {
    let closure = is_granted_closure();
    set_closure_name(&closure, closure_name(method, line));
    closure
}

/// `static function (IsGrantedContext $context, mixed $subject) { return
/// $context->user === $subject; }` (`subject_key`: `$subject[$key]`).
fn user_is_subject_closure(method: &str, line: u32, subject_key: Option<&'static str>) -> Value {
    let closure = Closure::object(move |args| {
        let subject = args.get(1).cloned().unwrap_or(Value::Null);
        let subject = match (subject_key, subject) {
            (Some(key), Value::Array(subject)) => {
                subject.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
            }
            (_, subject) => subject,
        };
        Value::Bool(context_property(args, "user").identical(&subject))
    });
    set_closure_name(&closure, closure_name(method, line));
    closure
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
        "admin" => (
            &[],
            Some(IsGranted::new(named_is_granted_closure(method, 23))),
        ),
        "withSubject" => (
            &["arg1Name", "arg2Name"],
            Some(IsGranted::new(named_is_granted_closure(method, 30)).with_subject("arg2Name")),
        ),
        "withSubjectArray" => (
            &["arg1Name", "arg2Name"],
            Some(
                IsGranted::new(named_is_granted_closure(method, 37))
                    .with_subject(php_array!["arg1Name", "arg2Name"]),
            ),
        ),
        "withMissingSubject" => (
            &[],
            Some(IsGranted::new(named_is_granted_closure(method, 44)).with_subject("non_existent")),
        ),
        "notFound" => (
            &[],
            Some(
                IsGranted::new(named_is_granted_closure(method, 51))
                    .with_message("Not found")
                    .with_status_code(404),
            ),
        ),
        "exceptionCodeInHttpException" => (
            &[],
            Some(
                IsGranted::new(named_is_granted_closure(method, 58))
                    .with_message("Exception Code Http")
                    .with_status_code(404)
                    .with_exception_code(10010),
            ),
        ),
        "exceptionCodeInAccessDeniedException" => (
            &[],
            Some(
                IsGranted::new(named_is_granted_closure(method, 65))
                    .with_message("Exception Code Access Denied")
                    .with_exception_code(10010),
            ),
        ),
        "withClosureAsSubject" => (
            &["post"],
            Some(
                IsGranted::new(user_is_subject_closure(method, 73, None))
                    .with_subject(Closure::object(|args| arg(args, "post"))),
            ),
        ),
        "withNestArgsInSubject" => (
            &["post", "arg2Name"],
            Some(
                IsGranted::new(user_is_subject_closure(method, 85, Some("author"))).with_subject(
                    Closure::object(|args| {
                        Value::Array(php_array!["author" => arg(args, "post"), "alias" => "bar"])
                    }),
                ),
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

#[rstest]
#[case::admin(Value::Null, "admin", 0, 23)]
#[case::with_subject(Value::from("bar"), "withSubject", 2, 30)]
#[case::with_subject_array(
    Value::Array(php_array!["arg1Name" => "bar", "arg2Name" => "bar"]),
    "withSubjectArray",
    2,
    37
)]
#[case::with_closure_as_subject(Value::from("bar"), "withClosureAsSubject", 1, 73)]
#[case::with_nest_args_in_subject(
    Value::Array(php_array!["author" => "bar", "alias" => "bar"]),
    "withNestArgsInSubject",
    2,
    85
)]
fn testAccessDeniedMessages(
    #[case] subject: Value,
    #[case] method: &str,
    #[case] num_of_arguments: usize,
    #[case] line: u32,
) {
    let expected_message = format!(
        "Access Denied. Closure {} returned false.",
        closure_name(method, line)
    );
    // `$authChecker` is the voter's checker too (`use (&$authChecker)`).
    let slot: Arc<OnceLock<Arc<AuthorizationChecker>>> = Arc::new(OnceLock::new());
    let voter_slot = Arc::clone(&slot);
    let auth_checker = Arc::new(AuthorizationChecker::new(
        Arc::new(TokenStorage::new()),
        Arc::new(AccessDecisionManager::with_voters(
            Voters::Iterable(Box::new(move || {
                let checker: Arc<dyn AuthorizationCheckerInterface> =
                    voter_slot.get().expect("the checker").clone();
                Ok(vec![
                    Box::new(ClosureVoter::new(checker, IsGrantedContext::object)) as _,
                ])
            })),
            None,
        )),
    ));
    slot.set(Arc::clone(&auth_checker))
        .ok()
        .expect("an empty slot");

    // avoid the error of the subject not being found in the request attributes
    let arguments = vec![Value::from("bar"); num_of_arguments];
    let listener = IsGrantedAttributeListener::new(auth_checker);

    let Err(e) =
        listener.on_kernel_controller_arguments(&event(methods_controller(method), arguments))
    else {
        panic!("an AccessDeniedException");
    };
    let e = security_error(&e);
    let Class::AccessDenied(denied) = &e.class else {
        panic!("an AccessDeniedException, not {}", e.class.name());
    };
    assert_eq!(expected_message, e.message);
    assert!(is_closure(&denied.attributes[0]));
    assert!(denied.subject.identical(&subject), "{:?}", denied.subject);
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

#[test]
fn testArgumentsAreMappedBeforeEvaluatingAClosureSubject() {
    let post = Value::new_object(php2rs_compatibility_tools::value::object::StdClass::default());
    let mapped = post.clone();

    let auth_checker = MockAuthorizationChecker::returning(true);
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        methods_controller("withClosureAsSubject"),
        vec![symfony_http_kernel::map_payload_attribute::MapRequestPayload::default().object()],
        request(),
        None,
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone()).with_map_request_payload(
        Arc::new(move |event| {
            event.set_arguments(vec![mapped.clone()]);
            Ok(())
        }),
    );
    listener.on_kernel_controller_arguments(&event).unwrap();

    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].1.identical(&post));
}

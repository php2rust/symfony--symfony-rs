//! Port of `Tests/EventListener/IsGrantedAttributeListenerTest.php`.
//!
//! The fixture controllers (`IsGrantedAttributeController`,
//! `IsGrantedAttributeMethodsController`) are [`Controller`]s with the
//! parameters and attributes reflection gives each action: the class's,
//! then the method's, and the controller object as their callable's
//! `$this` where an expression reads it.
//!
//! Upstream: symfony/security-http Tests/EventListener/IsGrantedAttributeListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::attribute::IsGranted;
use php2rs_rustfony_security_http::event_listener::IsGrantedAttributeListener;
use php2rs_rustfony_security_http::event_listener::is_granted_attribute_listener::{
    CONTROLLER_ARGUMENTS_IS_GRANTED, MapRequestPayload as MapPayload,
};
use rstest::rstest;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::event::{ControllerArgumentsEvent, ExpressionEvaluator, ResponseEvent};
use symfony_http_kernel::exception::{HttpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::map_payload_attribute::{
    MapQueryString, MapRequestPayload, MapUploadedFile,
};
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_core::authorization::access_decision_manager::Voters;
use symfony_security_core::authorization::authorization_checker::AuthorizationCheckerObject;
use symfony_security_core::authorization::expression_language::expression_language;
use symfony_security_core::authorization::voter::RoleVoter;
use symfony_security_core::authorization::voter::expression_voter::ExpressionVoter;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, Vote, VoterInterface, add_reason,
};
use symfony_security_core::authorization::{
    AccessDecisionManager, AuthorizationChecker, AuthorizationCheckerInterface,
};
use symfony_security_core::exception::Class;

use crate::common::{
    MockAuthorizationChecker, kernel, request, request_with_method, security_error,
};

const ATTRIBUTE_CONTROLLER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsGrantedAttributeController";
const AUTHORIZATION_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationChecker";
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
    if method == "withMappedVariadicSubject" {
        return action(
            METHODS_CONTROLLER,
            method,
            &[],
            vec![IsGranted::new("ROLE_ADMIN").with_subject("files").object()],
        )
        .with_parameters([Parameter::new("files").variadic()]);
    }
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
        "withMappedSubject" => (
            &["post"],
            Some(IsGranted::new("ROLE_ADMIN").with_subject("post")),
        ),
        "withMappedSubjectExpression" => (
            &["post"],
            Some(IsGranted::new("ROLE_ADMIN").with_subject(expression("args[\"post\"]"))),
        ),
        "withMappedSubjectArray" => (
            &["post", "arg2Name"],
            Some(IsGranted::new("ROLE_ADMIN").with_subject(php_array!["post", "arg2Name"])),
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

/// The anonymous `Voter` of `testAccessDeniedMessages`: it supports
/// `POST_VIEW` and denies it, with a reason.
struct PostViewVoter;

impl VoterInterface for PostViewVoter {
    fn vote(
        &self,
        _token: &TokenRef,
        _subject: &Value,
        attributes: &[Value],
        mut vote: Option<&mut Vote>,
    ) -> Result<i32, symfony_security_core::Error> {
        let mut result = ACCESS_ABSTAIN;
        for attribute in attributes {
            if !attribute.identical(&Value::from("POST_VIEW")) {
                continue;
            }
            result = ACCESS_DENIED;
            add_reason(&mut vote, "Because I can 😈.".to_owned());
        }
        Ok(result)
    }

    fn name(&self) -> String {
        "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\Voter@anonymous".to_owned()
    }
}

/// `$this->createStub(ExpressionLanguage::class)` whose `evaluate()`
/// returns `'bar'`.
struct BarExpressionLanguage;

impl symfony_http_kernel::event::ExpressionEvaluator for BarExpressionLanguage {
    fn evaluate(
        &self,
        _expression: &symfony_expression_language::expression::Expression,
        _values: &PhpArray,
    ) -> Result<Value, symfony_http_kernel::exception::Throwable> {
        Ok(Value::from("bar"))
    }
}

/// `$e->getAttributes()` equals `[$attribute]` (`assertEquals`: an
/// `Expression` by its source).
fn same_attribute(actual: &Value, expected: &Value) -> bool {
    use symfony_expression_language::expression::Expression;

    match (Expression::of(actual), Expression::of(expected)) {
        (Some(actual), Some(expected)) => actual.as_php_string() == expected.as_php_string(),
        (None, None) => actual.identical(expected),
        _ => false,
    }
}

#[rstest]
#[case::admin(
    Value::from("ROLE_ADMIN"),
    Value::Null,
    "admin",
    0,
    "Access Denied. The user doesn't have ROLE_ADMIN."
)]
#[case::with_subject(
    Value::from("ROLE_ADMIN"),
    Value::from("bar"),
    "withSubject",
    2,
    "Access Denied. The user doesn't have ROLE_ADMIN."
)]
#[case::with_subject_array(
    Value::from("ROLE_ADMIN"),
    Value::Array(php_array! { "arg1Name" => "bar", "arg2Name" => "bar" }),
    "withSubjectArray",
    2,
    "Access Denied. The user doesn't have ROLE_ADMIN."
)]
#[case::with_expression_in_attribute(
    expression("\"ROLE_ADMIN\" in role_names or is_granted(\"POST_VIEW\", subject)"),
    Value::from("bar"),
    "withExpressionInAttribute",
    1,
    "Access Denied. Because I can 😈. Expression (\"ROLE_ADMIN\" in role_names or is_granted(\"POST_VIEW\", subject)) is false."
)]
#[case::with_expression_in_subject(
    expression("user === subject"),
    Value::from("bar"),
    "withExpressionInSubject",
    1,
    "Access Denied. Expression (user === subject) is false."
)]
#[case::with_nested_expression_in_subject(
    expression("user === subject[\"author\"]"),
    Value::Array(php_array! { "author" => "bar", "alias" => "bar" }),
    "withNestedExpressionInSubject",
    2,
    "Access Denied. Expression (user === subject[\"author\"]) is false."
)]
fn testAccessDeniedMessages(
    #[case] attribute: Value,
    #[case] subject: Value,
    #[case] method: &str,
    #[case] num_of_arguments: usize,
    #[case] expected_message: &str,
) {
    // `$authChecker` is the ExpressionVoter's checker too (`use (&$authChecker)`).
    let slot: Arc<OnceLock<Arc<AuthorizationChecker>>> = Arc::new(OnceLock::new());
    let voter_slot = Arc::clone(&slot);
    let auth_checker = Arc::new(AuthorizationChecker::new(
        Arc::new(TokenStorage::new()),
        Arc::new(AccessDecisionManager::with_voters(
            Voters::Iterable(Box::new(move || {
                let checker: Arc<dyn AuthorizationCheckerInterface> =
                    voter_slot.get().expect("the checker").clone();
                Ok(vec![
                    Box::new(ExpressionVoter::new(
                        Arc::new(expression_language(None, &[]).expect("an expression language")),
                        None,
                        AuthorizationCheckerObject::value(AUTHORIZATION_CHECKER, checker),
                        None,
                    )) as Box<dyn VoterInterface>,
                    Box::new(RoleVoter::default()),
                    Box::new(PostViewVoter),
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

    let listener = IsGrantedAttributeListener::new(auth_checker)
        .with_expression_language(Arc::new(BarExpressionLanguage));

    let controller = if method.contains("Expression") {
        expression_controller(&Value::Object(Arc::new(MethodsControllerObject)), method)
    } else {
        methods_controller(method)
    };
    let e = listener
        .on_kernel_controller_arguments(&event(controller, arguments))
        .unwrap_err();
    let e = security_error(&e);
    assert!(e.is_a("AccessDeniedException"));
    assert_eq!(e.message, expected_message);
    let Class::AccessDenied(denied) = &e.class else {
        panic!("an AccessDeniedException");
    };
    assert_eq!(denied.attributes.len(), 1);
    assert!(same_attribute(&denied.attributes[0], &attribute));
    assert!(denied.subject.identical(&subject), "{:?}", denied.subject);
}

/// `new Expression($source)`.
fn expression(source: &str) -> Value {
    symfony_expression_language::expression::Expression::object(source)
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
    assert!(symfony_http_kernel::exception::instance_of(
        &*e,
        "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException"
    ));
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
            Value::new_object(php2rs_compatibility_tools::value::object::StdClass::default()),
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
            php2rs_rustfony_security_http::attribute::is_granted::IS_GRANTED
        )
    );
}

/// `new IsGrantedAttributeMethodsController()`: its public `$id` is 42.
#[derive(Debug)]
struct MethodsControllerObject;

impl php2rs_compatibility_tools::value::PhpObject for MethodsControllerObject {
    fn class(&self) -> &str {
        METHODS_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        php_array!["id" => 42]
    }
}

/// `[$controllerInstance, $method]` of the actions with expressions.
fn expression_controller(object: &Value, method: &str) -> Controller {
    use symfony_expression_language::expression::Expression;

    let (parameters, attribute): (&[&str], IsGranted) = match method {
        "withExpressionInAttribute" => (
            &["post"],
            IsGranted::new(Expression::object(
                "\"ROLE_ADMIN\" in role_names or is_granted(\"POST_VIEW\", subject)",
            ))
            .with_subject("post"),
        ),
        "withExpressionInSubject" => (
            &["post"],
            IsGranted::new(Expression::object("user === subject"))
                .with_subject(Expression::object("args[\"post\"].getAuthor()")),
        ),
        "withNestedExpressionInSubject" => (
            &["post", "arg2Name"],
            IsGranted::new(Expression::object("user === subject[\"author\"]")).with_subject(
                php_array![
                    "author" => Expression::object("args[\"post\"].getAuthor()"),
                    "alias" => "arg2Name",
                ],
            ),
        ),
        "withRequestAsSubject" => (
            &[],
            IsGranted::new("SOME_VOTER").with_subject(Expression::object("request")),
        ),
        _ => (
            &[],
            IsGranted::new("SOME_VOTER").with_subject(Expression::object("this.id")),
        ),
    };
    action(
        METHODS_CONTROLLER,
        method,
        parameters,
        vec![attribute.object()],
    )
    .with_callable(Value::Array(php_array![object.clone(), method]))
}

/// `$this->createMock(ExpressionLanguage::class)`: records each
/// `evaluate($expression, $values)` call and returns `author`.
#[derive(Default)]
struct MockExpressionLanguage {
    calls: std::sync::Mutex<Vec<(String, PhpArray)>>,
}

impl symfony_http_kernel::event::ExpressionEvaluator for MockExpressionLanguage {
    fn evaluate(
        &self,
        expression: &symfony_expression_language::expression::Expression,
        values: &PhpArray,
    ) -> Result<Value, symfony_http_kernel::exception::Throwable> {
        self.calls.lock().unwrap().push((
            expression.as_php_string().to_string_lossy().into_owned(),
            values.clone(),
        ));
        Ok(Value::from("author"))
    }
}

/// The source of an `Expression` object.
fn expression_source(value: &Value) -> String {
    symfony_expression_language::expression::Expression::of(value)
        .expect("an Expression")
        .as_php_string()
        .to_string_lossy()
        .into_owned()
}

fn same_object(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// The evaluator's one call: the expression, `args`, the request and the
/// controller.
fn assert_evaluated(
    expression_language: &MockExpressionLanguage,
    args: PhpArray,
    request: &symfony_http_foundation::request_stack::RequestHandle,
    controller: &Value,
) {
    use php2rs_compatibility_tools::value::Key;

    let calls = expression_language.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let (expression, values) = &calls[0];
    assert_eq!("args[\"post\"].getAuthor()", expression);
    assert_eq!(Some(&Value::Array(args)), values.get(&Key::from("args")));
    let seen_request = values
        .get(&Key::from("request"))
        .and_then(symfony_http_kernel::controller::as_request)
        .unwrap();
    assert!(seen_request.same(request));
    assert!(same_object(
        controller,
        values.get(&Key::from("this")).unwrap()
    ));
}

#[test]
fn testIsGrantedWithExpressionInAttribute() {
    let auth_checker = MockAuthorizationChecker::returning(true);

    let controller = Value::Object(Arc::new(MethodsControllerObject));
    let event = event(
        expression_controller(&controller, "withExpressionInAttribute"),
        strings(&["postVal"]),
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone());
    listener.on_kernel_controller_arguments(&event).unwrap();

    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert_eq!(
        "\"ROLE_ADMIN\" in role_names or is_granted(\"POST_VIEW\", subject)",
        expression_source(&calls[0].0)
    );
    assert!(calls[0].1.identical(&Value::from("postVal")));
}

#[test]
fn testIsGrantedWithExpressionInSubject() {
    let request = request();

    let auth_checker = MockAuthorizationChecker::returning(true);

    let controller_instance = Value::Object(Arc::new(MethodsControllerObject));
    let expression_language = Arc::new(MockExpressionLanguage::default());

    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        expression_controller(&controller_instance, "withExpressionInSubject"),
        strings(&["postVal"]),
        request.clone(),
        None,
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone())
        .with_expression_language(expression_language.clone());
    listener.on_kernel_controller_arguments(&event).unwrap();

    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert_eq!("user === subject", expression_source(&calls[0].0));
    assert!(calls[0].1.identical(&Value::from("author")));
    assert_evaluated(
        &expression_language,
        php_array!["post" => "postVal"],
        &request,
        &controller_instance,
    );
}

#[test]
fn testIsGrantedWithNestedExpressionInSubject() {
    let request = request();

    let auth_checker = MockAuthorizationChecker::returning(true);

    let controller_instance = Value::Object(Arc::new(MethodsControllerObject));
    let expression_language = Arc::new(MockExpressionLanguage::default());

    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        expression_controller(&controller_instance, "withNestedExpressionInSubject"),
        strings(&["postVal", "arg2Val"]),
        request.clone(),
        None,
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone())
        .with_expression_language(expression_language.clone());
    listener.on_kernel_controller_arguments(&event).unwrap();

    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert_eq!(
        "user === subject[\"author\"]",
        expression_source(&calls[0].0)
    );
    assert!(calls[0].1.identical(&Value::Array(
        php_array!["author" => "author", "alias" => "arg2Val"]
    )));
    assert_evaluated(
        &expression_language,
        php_array!["post" => "postVal", "arg2Name" => "arg2Val"],
        &request,
        &controller_instance,
    );
}

#[test]
fn testIsGrantedWithRequestAsSubject() {
    let request = request();

    let auth_checker = MockAuthorizationChecker::returning(true);

    let controller = Value::Object(Arc::new(MethodsControllerObject));
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        expression_controller(&controller, "withRequestAsSubject"),
        Vec::new(),
        request.clone(),
        None,
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone()).with_expression_language(
        Arc::new(symfony_expression_language::expression_language::ExpressionLanguage::new()),
    );
    listener.on_kernel_controller_arguments(&event).unwrap();

    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].0.identical(&Value::from("SOME_VOTER")));
    let subject = symfony_http_kernel::controller::as_request(&calls[0].1).unwrap();
    assert!(subject.same(&request));
}

#[test]
fn testIsGrantedWithControllerPropertyAsSubject() {
    let auth_checker = MockAuthorizationChecker::returning(true);

    let controller = Value::Object(Arc::new(MethodsControllerObject));
    let event = event(
        expression_controller(&controller, "withControllerPropertyAsSubject"),
        Vec::new(),
    );

    let listener = IsGrantedAttributeListener::new(auth_checker.clone()).with_expression_language(
        Arc::new(symfony_expression_language::expression_language::ExpressionLanguage::new()),
    );
    listener.on_kernel_controller_arguments(&event).unwrap();

    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].0.identical(&Value::from("SOME_VOTER")));
    assert!(calls[0].1.identical(&Value::Int(42)));
}

#[test]
fn testIsGrantedWithNonClassController() {
    // #[IsGranted('SOME_VOTER', new Expression('this'))] static fn () => true
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Bool(true))))
        .with_attributes([IsGranted::new("SOME_VOTER")
            .with_subject(symfony_expression_language::expression::Expression::object(
                "this",
            ))
            .object()]);
    let auth_checker = MockAuthorizationChecker::returning(true);

    let event = event(controller, Vec::new());

    let listener = IsGrantedAttributeListener::new(auth_checker.clone()).with_expression_language(
        Arc::new(symfony_expression_language::expression_language::ExpressionLanguage::new()),
    );
    listener.on_kernel_controller_arguments(&event).unwrap();

    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].0.identical(&Value::from("SOME_VOTER")));
    assert!(calls[0].1.is_null());
}

/// `new \stdClass()`.
fn std_class() -> Value {
    Value::new_object(php2rs_compatibility_tools::value::object::StdClass::default())
}

/// A post whose `getAuthor()` gives `author`.
#[derive(Debug)]
struct PostWithAuthor;

impl php2rs_compatibility_tools::value::PhpObject for PostWithAuthor {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getAuthor".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        name.eq_ignore_ascii_case("getAuthor")
            .then(|| Ok(Value::from("author")))
    }
}

/// `new ExpressionLanguage()`.
fn real_expression_language() -> Arc<dyn ExpressionEvaluator> {
    Arc::new(symfony_expression_language::expression_language::ExpressionLanguage::default())
}

/// `$mapRequestPayload`: sets the mapped arguments and counts its calls.
fn mapping_to(arguments: Vec<Value>) -> (Arc<AtomicUsize>, MapPayload) {
    let mappings = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&mappings);
    let map_request_payload: MapPayload = Arc::new(move |event| {
        event.set_arguments(arguments.clone());
        count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    (mappings, map_request_payload)
}

/// `provideSubjectsReadingUnmappedArguments()`: the method, the unmapped
/// arguments, the mapped arguments and the expected subject.
fn subjects_reading_unmapped_arguments(
    case: &str,
) -> (&'static str, Vec<Value>, Vec<Value>, Value) {
    let post = std_class();
    let payload = || MapRequestPayload::default().object();
    match case {
        "argument name" => (
            "withMappedSubject",
            vec![payload()],
            vec![post.clone()],
            post,
        ),
        "expression returning the argument" => (
            "withMappedSubjectExpression",
            vec![MapQueryString::default().object()],
            vec![post.clone()],
            post,
        ),
        "expression reading the argument" => (
            "withExpressionInSubject",
            vec![payload()],
            vec![Value::new_object(PostWithAuthor)],
            Value::from("author"),
        ),
        "array" => (
            "withMappedSubjectArray",
            vec![payload(), Value::from("arg2Value")],
            vec![post.clone(), Value::from("arg2Value")],
            Value::Array(php_array!["post" => post, "arg2Name" => "arg2Value"]),
        ),
        _ => {
            let files = vec![std_class(), std_class()];
            (
                "withMappedVariadicSubject",
                vec![MapUploadedFile::default().object()],
                files.clone(),
                Value::Array(PhpArray::list(files)),
            )
        }
    }
}

/// The controller of an action, with or without an expression.
fn any_controller(method: &str) -> Controller {
    match method {
        "withExpressionInSubject" | "withControllerPropertyAsSubject" => {
            expression_controller(&Value::Object(Arc::new(MethodsControllerObject)), method)
        }
        _ => methods_controller(method),
    }
}

#[rstest]
#[case::argument_name("argument name")]
#[case::expression_returning_the_argument("expression returning the argument")]
#[case::expression_reading_the_argument("expression reading the argument")]
#[case::array("array")]
#[case::variadic("variadic")]
fn testArgumentsAreMappedBeforeCheckingSubjectsThatReadThem(#[case] case: &str) {
    let (method, unmapped_arguments, mapped_arguments, expected_subject) =
        subjects_reading_unmapped_arguments(case);
    let auth_checker = MockAuthorizationChecker::returning(true);

    let (mappings, map_request_payload) = mapping_to(mapped_arguments);

    let listener = IsGrantedAttributeListener::new(auth_checker.clone())
        .with_expression_language(real_expression_language())
        .with_map_request_payload(map_request_payload);
    listener
        .on_kernel_controller_arguments(&event(any_controller(method), unmapped_arguments))
        .unwrap();

    assert_eq!(1, mappings.load(Ordering::SeqCst));
    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].1.identical(&expected_subject), "{:?}", calls[0].1);
}

/// An `ExpressionLanguage` that keeps the names of each `lint()`.
struct LintingExpressionLanguage {
    inner: Arc<dyn ExpressionEvaluator>,
    linted_names: Mutex<Vec<Vec<String>>>,
}

impl ExpressionEvaluator for LintingExpressionLanguage {
    fn evaluate(
        &self,
        expression: &symfony_expression_language::expression::Expression,
        values: &PhpArray,
    ) -> Result<Value, Throwable> {
        self.inner.evaluate(expression, values)
    }

    fn reads_only(
        &self,
        expression: &symfony_expression_language::expression::Expression,
        names: &[&str],
    ) -> bool {
        self.linted_names
            .lock()
            .unwrap()
            .push(names.iter().map(|name| (*name).to_owned()).collect());

        self.inner.reads_only(expression, names)
    }
}

#[test]
fn testExpressionSubjectIsLintedByTheExpressionLanguageThatEvaluatesIt() {
    let expression_language = Arc::new(LintingExpressionLanguage {
        inner: real_expression_language(),
        linted_names: Mutex::default(),
    });

    let event = event(
        methods_controller("withMappedSubjectExpression"),
        vec![MapRequestPayload::default().object()],
    );

    let (_, map_request_payload) = mapping_to(vec![std_class()]);
    let listener = IsGrantedAttributeListener::new(MockAuthorizationChecker::returning(true))
        .with_expression_language(expression_language.clone())
        .with_map_request_payload(map_request_payload);
    listener.on_kernel_controller_arguments(&event).unwrap();

    assert_eq!(
        vec![vec!["request".to_owned(), "this".to_owned()]],
        *expression_language.linted_names.lock().unwrap()
    );
}

#[rstest]
#[case::no_subject("admin", &[], Value::Null)]
#[case::another_argument("withSubject", &["arg2Value"], Value::from("arg2Value"))]
#[case::expression_not_reading_the_arguments("withControllerPropertyAsSubject", &[], Value::Int(42))]
fn testArgumentsAreNotMappedForSubjectsThatDoNotReadThem(
    #[case] method: &str,
    #[case] other_arguments: &[&str],
    #[case] expected_subject: Value,
) {
    let auth_checker = MockAuthorizationChecker::returning(true);

    let mut unmapped_arguments = vec![MapRequestPayload::default().object()];
    unmapped_arguments.extend(strings(other_arguments));

    let (mappings, map_request_payload) = mapping_to(Vec::new());
    let listener = IsGrantedAttributeListener::new(auth_checker.clone())
        .with_expression_language(real_expression_language())
        .with_map_request_payload(map_request_payload);
    listener
        .on_kernel_controller_arguments(&event(any_controller(method), unmapped_arguments))
        .unwrap();

    assert_eq!(0, mappings.load(Ordering::SeqCst));
    let calls = auth_checker.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].1.identical(&expected_subject), "{:?}", calls[0].1);
}

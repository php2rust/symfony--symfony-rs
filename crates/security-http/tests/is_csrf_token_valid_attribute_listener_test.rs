//! Port of `Tests/EventListener/IsCsrfTokenValidAttributeListenerTest.php`.
//!
//! The fixture controllers (`IsCsrfTokenValidAttributeController`,
//! `IsCsrfTokenValidAttributeMethodsController`) are [`Controller`]s with
//! the parameters and attributes reflection gives each action, and the
//! controller object as their callable's `$this`.
//!
//! Upstream: symfony/security-http Tests/EventListener/IsCsrfTokenValidAttributeListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpObject, PhpString, Value, php_array,
};
use php2rs_rustfony_security_http::attribute::IsCsrfTokenValid;
use php2rs_rustfony_security_http::event_listener::IsCsrfTokenValidAttributeListener;
use php2rs_rustfony_security_http::exception::INVALID_CSRF_TOKEN_EXCEPTION;
use rstest::rstest;
use symfony_event_dispatcher::{Callable, EventDispatcher, EventDispatcherInterface, Listener};
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::request::{Content, Create, Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::argument_resolver::ArgumentResolver;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::controller_attributes_listener::{
    BeforeControllerEvent, ControllerAttributesListener,
};
use symfony_http_kernel::controller_resolver::{ClassRegistry, ClosureObject, ControllerResolver};
use symfony_http_kernel::event::{ControllerArgumentsEvent, ExpressionEvaluator, ResponseEvent};
use symfony_http_kernel::exception::{HttpException, Throwable, instance_of, message_of};
use symfony_http_kernel::http_kernel::{HttpKernel, HttpKernelInterface, KernelEvents, Options};
use symfony_security_csrf::csrf_token::CsrfToken;

use crate::common::{MockCsrfTokenManager, kernel};

const ATTRIBUTE_CONTROLLER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsCsrfTokenValidAttributeController";
const METHODS_CONTROLLER: &str = "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\IsCsrfTokenValidAttributeMethodsController";

/// An instance of a fixture controller class.
#[derive(Debug)]
struct ControllerObject(&'static str);

impl PhpObject for ControllerObject {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn controller_object(class: &'static str) -> Value {
    Value::Object(Arc::new(ControllerObject(class)))
}

/// `new IsCsrfTokenValidAttributeController()`: an invokable class with
/// `#[IsCsrfTokenValid('foo')]`.
fn attribute_controller() -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!("{ATTRIBUTE_CONTROLLER}::__invoke"))
        .with_callable(controller_object(ATTRIBUTE_CONTROLLER))
        .with_attributes([IsCsrfTokenValid::new("foo").object()])
}

/// `[$controller, $method]` of `IsCsrfTokenValidAttributeMethodsController`.
fn methods_controller_of(object: &Value, method: &str) -> Controller {
    let (parameters, attribute): (&[&str], Option<IsCsrfTokenValid>) = match method {
        "withDefaultTokenKey" => (&[], Some(IsCsrfTokenValid::new("foo"))),
        "withCustomExpressionId" => (
            &["id"],
            Some(IsCsrfTokenValid::new(Expression::object(
                "\"foo_\" ~ args.id",
            ))),
        ),
        "withCustomTokenKey" => (
            &[],
            Some(IsCsrfTokenValid::new("foo").with_token_key("my_token_key")),
        ),
        "withInvalidTokenKey" => (
            &[],
            Some(IsCsrfTokenValid::new("foo").with_token_key("invalid_token_key")),
        ),
        "withDeleteMethod" => (
            &[],
            Some(IsCsrfTokenValid::new("foo").with_methods(["DELETE"])),
        ),
        "withGetOrPostMethod" => (
            &[],
            Some(IsCsrfTokenValid::new("foo").with_methods(["GET", "POST"])),
        ),
        "withPostMethodAndInvalidTokenKey" => (
            &[],
            Some(
                IsCsrfTokenValid::new("foo")
                    .with_token_key("invalid_token_key")
                    .with_methods(["POST"]),
            ),
        ),
        "withCustomTokenSourceQuery" => (
            &[],
            Some(IsCsrfTokenValid::new("foo").with_token_source(IsCsrfTokenValid::SOURCE_QUERY)),
        ),
        "withCustomTokenSourceQueryPayload" => (
            &[],
            Some(IsCsrfTokenValid::new("foo").with_token_source(
                IsCsrfTokenValid::SOURCE_QUERY | IsCsrfTokenValid::SOURCE_PAYLOAD,
            )),
        ),
        "withCustomTokenSourceHeaderAndCustomSourceToken" => (
            &[],
            Some(
                IsCsrfTokenValid::new("foo")
                    .with_token_key("my_token_key")
                    .with_token_source(IsCsrfTokenValid::SOURCE_HEADER),
            ),
        ),
        _ => (&[], None),
    };
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!("{METHODS_CONTROLLER}::{method}"))
        .with_callable(Value::Array(php_array![object.clone(), method]))
        .with_parameters(parameters.iter().map(|name| Parameter::new(*name)))
        .with_attributes(attribute.map(IsCsrfTokenValid::object))
}

fn methods_controller(method: &str) -> Controller {
    methods_controller_of(&controller_object(METHODS_CONTROLLER), method)
}

/// `new Request($query, $request, [], [], [], $server, $content)`.
fn new_request(
    query: PhpArray,
    request: PhpArray,
    server: PhpArray,
    content: Option<&str>,
) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            query,
            request,
            server,
            content: content.map_or(Content::Null, |c| Content::String(PhpString::from(c))),
            ..Default::default()
        })
        .unwrap(),
    )
}

/// `new Request([], $request)`, with `setMethod($method)` when given.
fn post_request(request: PhpArray, method: Option<&str>) -> RequestHandle {
    let handle = new_request(PhpArray::new(), request, PhpArray::new(), None);
    if let Some(method) = method {
        handle.with_mut(|r| r.set_method(method));
    }
    handle
}

fn token_request(method: Option<&str>) -> RequestHandle {
    post_request(php_array!["_token" => "bar"], method)
}

/// `new ControllerArgumentsEvent($kernel, $controller, $arguments,
/// $request, null)`.
fn event(
    controller: Controller,
    arguments: Vec<Value>,
    request: RequestHandle,
) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(kernel(), controller, arguments, request, None)
}

/// The tokens the manager checked: `isTokenValid(new CsrfToken('foo',
/// 'bar'))` once.
fn assert_checked(manager: &MockCsrfTokenManager, expected: &[(&str, &str)]) {
    let checked = manager.checked.lock().unwrap();
    let expected: Vec<CsrfToken> = expected
        .iter()
        .map(|(id, value)| CsrfToken::new(*id, Some(value)))
        .collect();
    assert_eq!(expected, *checked);
}

fn assert_invalid_csrf_token(result: Result<(), Throwable>) {
    let Err(e) = result else {
        panic!("an InvalidCsrfTokenException");
    };
    assert!(instance_of(&*e, INVALID_CSRF_TOKEN_EXCEPTION), "{e:?}");
}

/// Runs `onKernelControllerArguments()` with a manager that answers
/// `valid`.
fn run(
    controller: Controller,
    request: RequestHandle,
) -> (Arc<MockCsrfTokenManager>, Result<(), Throwable>) {
    let csrf_token_manager = MockCsrfTokenManager::returning(true);
    let listener = IsCsrfTokenValidAttributeListener::new(csrf_token_manager.clone(), None);
    let result = listener.on_kernel_controller_arguments(&event(controller, Vec::new(), request));
    (csrf_token_manager, result)
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyOnInvokableClass() {
    let (manager, result) = run(attribute_controller(), token_request(None));
    result.unwrap();
    assert_checked(&manager, &[("foo", "bar")]);
}

#[test]
fn testNothingHappensWithNoConfig() {
    let (manager, result) = run(
        methods_controller("noAttribute"),
        new_request(PhpArray::new(), PhpArray::new(), PhpArray::new(), None),
    );
    result.unwrap();
    assert_checked(&manager, &[]);
}

#[test]
fn testIsCsrfTokenValidCalledCorrectly() {
    let (manager, result) = run(
        methods_controller("withDefaultTokenKey"),
        token_request(None),
    );
    result.unwrap();
    assert_checked(&manager, &[("foo", "bar")]);
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyInPayload() {
    let request = new_request(
        PhpArray::new(),
        PhpArray::new(),
        php_array!["CONTENT_TYPE" => "application/json"],
        Some(r#"{"_token":"bar"}"#),
    );
    let (manager, result) = run(methods_controller("withDefaultTokenKey"), request);
    result.unwrap();
    assert_checked(&manager, &[("foo", "bar")]);
}

/// `$this->createMock(ExpressionLanguage::class)`: records each
/// `evaluate($expression, $values)` call and returns `foo_123`.
#[derive(Default)]
struct MockExpressionLanguage {
    calls: Mutex<Vec<(String, PhpArray)>>,
}

impl ExpressionEvaluator for MockExpressionLanguage {
    fn evaluate(&self, expression: &Expression, values: &PhpArray) -> Result<Value, Throwable> {
        self.calls.lock().unwrap().push((
            expression.as_php_string().to_string_lossy().into_owned(),
            values.clone(),
        ));
        Ok(Value::from("foo_123"))
    }
}

fn same_object(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyWithCustomExpressionId() {
    let request = new_request(
        php_array!["id" => "123"],
        php_array!["_token" => "bar"],
        PhpArray::new(),
        None,
    );
    let controller = controller_object(METHODS_CONTROLLER);

    let csrf_token_manager = MockCsrfTokenManager::returning(true);
    let expression_language = Arc::new(MockExpressionLanguage::default());

    let event = event(
        methods_controller_of(&controller, "withCustomExpressionId"),
        vec![Value::from("123")],
        request.clone(),
    );

    let listener = IsCsrfTokenValidAttributeListener::new(
        csrf_token_manager.clone(),
        Some(expression_language.clone()),
    );
    listener.on_kernel_controller_arguments(&event).unwrap();

    assert_checked(&csrf_token_manager, &[("foo_123", "bar")]);
    let calls = expression_language.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let (expression, values) = &calls[0];
    assert_eq!("\"foo_\" ~ args.id", expression);
    assert_eq!(
        Some(&Value::Array(php_array!["id" => "123"])),
        values.get(&Key::from("args"))
    );
    let seen_request = values
        .get(&Key::from("request"))
        .and_then(as_request)
        .unwrap();
    assert!(seen_request.same(&request));
    assert!(same_object(
        &controller,
        values.get(&Key::from("this")).unwrap()
    ));
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyWithClosureId() {
    let request = post_request(php_array!["_token" => "bar"], None);
    let controller = controller_object(METHODS_CONTROLLER);

    let csrf_token_manager = MockCsrfTokenManager::returning(true);

    let event = event(
        methods_controller_of(&controller, "withCustomExpressionId"),
        vec![Value::from("123")],
        request.clone(),
    );

    let seen = Arc::new(Mutex::new((Value::Null, Value::Null)));
    let seen_in = seen.clone();
    let attribute = IsCsrfTokenValid::new(Closure::object(move |args| {
        *seen_in.lock().unwrap() = (args[2].clone(), args[1].clone());
        let Value::Array(arguments) = &args[0] else {
            return Value::Null;
        };
        let id = arguments
            .get(&Key::from("id"))
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        Value::from(format!("foo_{}", id.to_string_lossy()))
    }));

    let listener = IsCsrfTokenValidAttributeListener::new(csrf_token_manager.clone(), None);
    listener
        .on_kernel_controller_attribute(&ControllerAttributeEvent::new(
            attribute.object(),
            AttributeKernelEvent::ControllerArguments(event),
        ))
        .unwrap();

    assert_checked(&csrf_token_manager, &[("foo_123", "bar")]);
    let (seen_controller, seen_request) = seen.lock().unwrap().clone();
    assert!(same_object(&controller, &seen_controller));
    assert!(as_request(&seen_request).unwrap().same(&request));
}

#[test]
fn testNonStringIdThrows() {
    let event = event(
        methods_controller("withCustomExpressionId"),
        vec![Value::from("123")],
        post_request(php_array!["_token" => "bar"], None),
    );

    let attribute = IsCsrfTokenValid::new(Closure::object(|_| Value::Int(42)));

    let listener =
        IsCsrfTokenValidAttributeListener::new(MockCsrfTokenManager::returning(true), None);

    let Err(e) = listener.on_kernel_controller_attribute(&ControllerAttributeEvent::new(
        attribute.object(),
        AttributeKernelEvent::ControllerArguments(event),
    )) else {
        panic!("a TypeError");
    };
    assert!(instance_of(&*e, "TypeError"), "{e:?}");
    assert!(
        message_of(&*e)
            .to_string_lossy()
            .contains("must evaluate to a string, \"int\" given"),
        "{e:?}"
    );
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyWithCustomTokenKey() {
    let (manager, result) = run(
        methods_controller("withCustomTokenKey"),
        post_request(php_array!["my_token_key" => "bar"], None),
    );
    result.unwrap();
    assert_checked(&manager, &[("foo", "bar")]);
}

#[test]
fn testIsCsrfTokenValidThrowExceptionWhenInvalidMatchingToken() {
    let (manager, result) = run(
        methods_controller("withInvalidTokenKey"),
        token_request(None),
    );
    assert_invalid_csrf_token(result);
    assert_checked(&manager, &[]);
}

#[test]
fn testIsCsrfTokenValidThrowExceptionWhenMissingRequestToken() {
    let (manager, result) = run(
        methods_controller("withDefaultTokenKey"),
        new_request(PhpArray::new(), PhpArray::new(), PhpArray::new(), None),
    );
    assert_invalid_csrf_token(result);
    assert_checked(&manager, &[]);
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyWithDeleteMethod() {
    let (manager, result) = run(
        methods_controller("withDeleteMethod"),
        token_request(Some("DELETE")),
    );
    result.unwrap();
    assert_checked(&manager, &[("foo", "bar")]);
}

#[test]
fn testIsCsrfTokenValidIgnoredWithNonMatchingMethod() {
    let (manager, result) = run(
        methods_controller("withDeleteMethod"),
        token_request(Some("POST")),
    );
    result.unwrap();
    assert_checked(&manager, &[]);
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyWithGetOrPostMethodWithGetMethod() {
    let (manager, result) = run(
        methods_controller("withGetOrPostMethod"),
        token_request(Some("GET")),
    );
    result.unwrap();
    assert_checked(&manager, &[("foo", "bar")]);
}

#[test]
fn testIsCsrfTokenValidCalledCorrectlyWithGetOrPostMethodWithHeadMethod() {
    let (manager, result) = run(
        methods_controller("withGetOrPostMethod"),
        token_request(Some("HEAD")),
    );
    result.unwrap();
    assert_checked(&manager, &[("foo", "bar")]);
}

#[test]
fn testIsCsrfTokenValidIgnoredWithGetOrPostMethodWithPutMethod() {
    let (manager, result) = run(
        methods_controller("withGetOrPostMethod"),
        token_request(Some("PUT")),
    );
    result.unwrap();
    assert_checked(&manager, &[]);
}

#[test]
fn testIsCsrfTokenValidThrowExceptionWithInvalidTokenKeyAndPostMethod() {
    let (manager, result) = run(
        methods_controller("withPostMethodAndInvalidTokenKey"),
        token_request(Some("POST")),
    );
    assert_invalid_csrf_token(result);
    assert_checked(&manager, &[]);
}

#[test]
fn testIsCsrfTokenValidIgnoredWithInvalidTokenKeyAndUnavailableMethod() {
    let (manager, result) = run(
        methods_controller("withPostMethodAndInvalidTokenKey"),
        token_request(Some("PUT")),
    );
    result.unwrap();
    assert_checked(&manager, &[]);
}

/// `provideTokenSourceScenarios()`.
fn token_source_request(case: &str) -> RequestHandle {
    match case {
        "query_payload" => new_request(
            php_array!["_token" => "bar_query"],
            PhpArray::new(),
            php_array!["CONTENT_TYPE" => "application/json"],
            Some(r#"{"_token":"bar_payload"}"#),
        ),
        "header" => new_request(
            php_array!["my_token_key" => "bar_query"],
            php_array!["my_token_key" => "bar_payload"],
            php_array!["HTTP_MY_TOKEN_KEY" => "bar_header"],
            None,
        ),
        _ => new_request(
            php_array!["_token" => "bar_query"],
            php_array!["_token" => "bar_payload"],
            PhpArray::new(),
            None,
        ),
    }
}

#[rstest]
#[case::payload_default("payload", "withDefaultTokenKey", "bar_payload")]
#[case::query("payload", "withCustomTokenSourceQuery", "bar_query")]
#[case::query_payload("query_payload", "withCustomTokenSourceQueryPayload", "bar_payload")]
#[case::header_and_custom_source_token(
    "header",
    "withCustomTokenSourceHeaderAndCustomSourceToken",
    "bar_header"
)]
fn testIsCsrfTokenValidCalledCorrectlyWithCustomTokenSource(
    #[case] request: &str,
    #[case] attribute_method: &str,
    #[case] expected_token_value: &str,
) {
    let (manager, result) = run(
        methods_controller(attribute_method),
        token_source_request(request),
    );
    result.unwrap();
    assert_checked(&manager, &[("foo", expected_token_value)]);
}

#[test]
fn testonKernelControllerAttributeDelegatesControllerArgumentsEvent() {
    let request = post_request(php_array!["_token" => "bar"], None);

    let csrf_token_manager = MockCsrfTokenManager::returning(true);

    let controller_event = event(attribute_controller(), Vec::new(), request);

    let listener = IsCsrfTokenValidAttributeListener::new(csrf_token_manager.clone(), None);
    listener
        .on_kernel_controller_attribute(&ControllerAttributeEvent::new(
            IsCsrfTokenValid::new("foo").object(),
            AttributeKernelEvent::ControllerArguments(controller_event),
        ))
        .unwrap();
    assert_checked(&csrf_token_manager, &[("foo", "bar")]);
}

#[test]
fn testonKernelControllerAttributeIgnoresResponseEvent() {
    let csrf_token_manager = MockCsrfTokenManager::returning(true);
    let event = ResponseEvent::new(
        kernel(),
        new_request(PhpArray::new(), PhpArray::new(), PhpArray::new(), None),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        Handle::new(Response::default()),
        None,
    );

    let listener = IsCsrfTokenValidAttributeListener::new(csrf_token_manager.clone(), None);
    listener
        .on_kernel_controller_attribute(&ControllerAttributeEvent::new(
            IsCsrfTokenValid::new("foo").object(),
            AttributeKernelEvent::Response(event),
        ))
        .unwrap();
    assert_checked(&csrf_token_manager, &[]);
}

/// PHPUnit runs it in a process of its own, without a
/// `ControllerAttributesListener`. Here another test may have made one, so
/// the subscription is written out.
#[test]
fn testKernelWithoutControllerAttributesListenerChecksToken() {
    let csrf_token_manager = MockCsrfTokenManager::returning(false);

    let dispatcher = Arc::new(EventDispatcher::new());
    let listener: Arc<dyn Callable> = Arc::new(IsCsrfTokenValidAttributeListener::new(
        csrf_token_manager.clone(),
        None,
    ));
    dispatcher
        .add_listener(
            KernelEvents::CONTROLLER_ARGUMENTS,
            Listener::closure(move |event, name, dispatcher| {
                listener.call("onKernelControllerArguments", event, name, dispatcher)
            }),
            25,
        )
        .unwrap();
    let kernel = HttpKernel::new(
        dispatcher,
        Arc::new(ControllerResolver::new(
            Arc::new(ClassRegistry::new()),
            None,
        )),
        Options {
            request_stack: None,
            argument_resolver: Arc::new(ArgumentResolver::default()),
            handle_all_throwables: false,
        },
    );

    let mut request = Request::create_with(
        "/",
        Create {
            method: Some("POST".into()),
            parameters: php_array!["_token" => "bar"],
            ..Create::default()
        },
    )
    .unwrap();
    let controller =
        Controller::new(|_| Ok(ControllerResult::Response(Handle::new(Response::default()))))
            .with_attributes([IsCsrfTokenValid::new("foo").object()]);
    request.attributes_mut().set(
        "_controller",
        Value::new_object(ClosureObject::anonymous(controller, Vec::<String>::new())),
    );

    let Err(e) = kernel.handle(
        &Handle::new(request),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        false,
    ) else {
        panic!("InvalidCsrfTokenException expected");
    };

    assert!(instance_of(&*e, INVALID_CSRF_TOKEN_EXCEPTION), "{e}");
    assert_eq!(
        vec![CsrfToken::new("foo", Some("bar"))],
        *csrf_token_manager.checked.lock().unwrap()
    );
}

#[test]
fn testTheThrownExceptionCarriesA403StatusAndIsNotAnAuthenticationFailure() {
    let (_, result) = run(
        methods_controller("withInvalidTokenKey"),
        token_request(None),
    );

    let e = result.unwrap_err();
    assert!(instance_of(&*e, INVALID_CSRF_TOKEN_EXCEPTION));
    assert_eq!(
        403,
        e.downcast_ref::<HttpException>().unwrap().get_status_code()
    );
    // an AuthenticationException would be turned into a login redirect by the firewall
    assert!(!instance_of(
        &*e,
        "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException"
    ));
}

#[test]
fn testInvalidTokenIsPassedToTheControllerParameterTypedToReceiveIt() {
    let attributes_listener = ControllerAttributesListener::new(vec![(
        KernelEvents::CONTROLLER_ARGUMENTS.to_owned(),
        vec![
            php2rs_rustfony_security_http::attribute::is_csrf_token_valid::IS_CSRF_TOKEN_VALID
                .to_owned(),
        ],
    )]);
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(IsCsrfTokenValidAttributeListener::new(
            MockCsrfTokenManager::returning(false),
            None,
        )))
        .unwrap();
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_parameters([Parameter::new("exception")
            .typed(INVALID_CSRF_TOKEN_EXCEPTION)
            .nullable()
            .with_default(Value::Null)])
        .with_attributes([IsCsrfTokenValid::new("foo").object()]);
    let event = event(controller, vec![Value::Null], token_request(None));

    attributes_listener
        .before_controller(
            &BeforeControllerEvent::ControllerArguments(event.clone()),
            KernelEvents::CONTROLLER_ARGUMENTS,
            &dispatcher,
        )
        .unwrap();

    let arguments = event.get_arguments();
    assert_eq!(
        INVALID_CSRF_TOKEN_EXCEPTION,
        arguments[0].as_object().unwrap().class()
    );
}

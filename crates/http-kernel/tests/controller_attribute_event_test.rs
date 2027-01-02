//! ControllerAttributeEventTest.php at symfony/http-kernel v8.2.3. Names
//! and assertions are PHPUnit's.
//!
//! Upstream: symfony/http-kernel Tests/Event/ControllerAttributeEventTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::controller::{as_request, request_value};
use php2rs_rustfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use php2rs_rustfony_http_kernel::event::{
    ControllerArgumentsEvent, ControllerArgumentsMetadata, ControllerEvent, ResponseEvent,
};
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::response::Response;

use crate::event_fixtures::{
    MAIN_REQUEST, MockExpressionLanguage, action, attribute_controller, called_once_with,
    empty_closure, kernel, request,
};

fn std_class() -> Value {
    Value::new_object(StdClass::default())
}

#[test]
fn testEvaluateReturnsValueForNonExpressionOrClosure() {
    let controller_event =
        ControllerEvent::new(kernel(), empty_closure(), request(), Some(MAIN_REQUEST));
    let event = ControllerAttributeEvent::new(
        std_class(),
        AttributeKernelEvent::Controller(controller_event),
    );

    assert_eq!(
        Value::string("value"),
        event.evaluate(&Value::string("value"), None).unwrap()
    );
}

#[test]
fn testEvaluateDelegatesToControllerEvent() {
    let request = request();
    let object = attribute_controller();
    let controller_event = ControllerEvent::new(
        kernel(),
        action(&object),
        request.clone(),
        Some(MAIN_REQUEST),
    );

    let expression_language = Arc::new(MockExpressionLanguage::new(request_value(&request)));

    let event = ControllerAttributeEvent::new(
        std_class(),
        AttributeKernelEvent::Controller(controller_event),
    )
    .with_expression_language(expression_language.clone());

    let result = event
        .evaluate(&Expression::object("request"), None)
        .unwrap();
    assert_eq!(
        (
            as_request(&result).is_some_and(|r| r.same(&request)),
            called_once_with(
                &expression_language,
                "request",
                &request,
                &PhpArray::new(),
                &object
            )
        ),
        (true, true)
    );
}

#[test]
fn testEvaluateDelegatesToControllerArgumentsEvent() {
    let request = request();
    let object = attribute_controller();
    let controller_event = ControllerEvent::new(
        kernel(),
        action(&object),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let arguments_event = ControllerArgumentsEvent::new(
        kernel(),
        controller_event,
        vec![Value::string("value")],
        request.clone(),
        Some(MAIN_REQUEST),
    );

    let expression_language = Arc::new(MockExpressionLanguage::new(Value::string("value")));

    let event = ControllerAttributeEvent::new(
        std_class(),
        AttributeKernelEvent::ControllerArguments(arguments_event),
    )
    .with_expression_language(expression_language.clone());

    let result = event
        .evaluate(&Expression::object("args[\"baz\"]"), None)
        .unwrap();
    assert_eq!(
        (
            result,
            called_once_with(
                &expression_language,
                "args[\"baz\"]",
                &request,
                &php_array! { "baz" => "value" },
                &object
            )
        ),
        (Value::string("value"), true)
    );
}

#[test]
fn testEvaluateDelegatesToControllerMetadata() {
    let request = request();
    let object = attribute_controller();
    let kernel = kernel();
    let controller_event = ControllerEvent::new(
        kernel.clone(),
        action(&object),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let arguments_event = ControllerArgumentsEvent::new(
        kernel.clone(),
        controller_event.clone(),
        vec![Value::string("value")],
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let metadata = ControllerArgumentsMetadata::new(controller_event, arguments_event);
    let response_event = ResponseEvent::new(
        kernel,
        request.clone(),
        MAIN_REQUEST,
        Handle::new(Response::default()),
        Some(metadata),
    );

    let expression_language = Arc::new(MockExpressionLanguage::new(Value::string("value")));

    let event =
        ControllerAttributeEvent::new(std_class(), AttributeKernelEvent::Response(response_event))
            .with_expression_language(expression_language.clone());

    let result = event
        .evaluate(&Expression::object("args[\"baz\"]"), None)
        .unwrap();
    assert_eq!(
        (
            result,
            called_once_with(
                &expression_language,
                "args[\"baz\"]",
                &request,
                &php_array! { "baz" => "value" },
                &object
            )
        ),
        (Value::string("value"), true)
    );
}

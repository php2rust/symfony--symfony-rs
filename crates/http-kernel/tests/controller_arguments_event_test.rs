//! ControllerArgumentsEventTest.php at symfony/http-kernel v8.2.3. Names
//! and assertions are PHPUnit's; `AttributeController` declares the
//! attributes PHP's reflection finds.
//!
//! Upstream: symfony/http-kernel Tests/Event/ControllerArgumentsEventTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::controller::as_request;
use php2rs_rustfony_http_kernel::event::{ControllerArgumentsEvent, ControllerEvent};
use symfony_expression_language::expression::Expression;

use crate::event_fixtures::{
    ATTRIBUTE_CONTROLLER, BAR, BAZ, MAIN_REQUEST, MockExpressionLanguage, action,
    attribute_controller, bar, baz, called_once_with, controller, empty_closure, equals, is_a,
    kernel, request,
};

fn grouped(bars: &[&str]) -> Value {
    let mut grouped = PhpArray::new();
    grouped.insert(
        BAR,
        Value::Array(PhpArray::list(bars.iter().map(|value| bar(value)))),
    );
    grouped.insert(BAZ, Value::Array(PhpArray::list([baz()])));
    Value::Array(grouped)
}

/// `$a === $b` for two arrays of objects.
fn same(a: &PhpArray, b: &PhpArray) -> bool {
    Value::Array(a.clone()).identical(&Value::Array(b.clone()))
}

#[test]
fn testControllerArgumentsEvent() {
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        empty_closure(),
        vec![Value::string("test")],
        request(),
        Some(MAIN_REQUEST),
    );
    assert_eq!(vec![Value::string("test")], event.get_arguments());
}

#[test]
fn testSetAttributes() {
    let controller = empty_closure();
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        controller.clone(),
        vec![Value::string("test")],
        request(),
        Some(MAIN_REQUEST),
    );
    event.set_controller(controller, Some(PhpArray::new()));

    assert_eq!(PhpArray::new(), event.get_attributes(None));
}

#[test]
fn testGetAttributes() {
    let controller = controller(attribute_controller(), true);
    let request = request();

    let controller_event =
        ControllerEvent::new(kernel(), controller.clone(), request, Some(MAIN_REQUEST));

    let event = ControllerArgumentsEvent::new(
        kernel(),
        controller_event.clone(),
        vec![Value::string("test")],
        self::request(),
        Some(MAIN_REQUEST),
    );

    let declared = equals(
        &grouped(&["class", "method"]),
        &Value::Array(event.get_attributes(None)),
    );

    let attributes = PhpArray::list([bar("class"), bar("method"), bar("foo"), baz()]);
    event.set_controller(controller, Some(attributes.clone()));

    assert_eq!(
        (
            declared,
            equals(
                &grouped(&["class", "method", "foo"]),
                &Value::Array(event.get_attributes(None))
            ),
            equals(
                &Value::Array(attributes),
                &Value::Array(event.get_attributes(Some("*")))
            ),
            same(
                &controller_event.get_attributes(None),
                &event.get_attributes(None)
            ),
        ),
        (true, true, true, true)
    );
}

#[test]
fn testGetAttributesByClassName() {
    let controller = controller(attribute_controller(), true);
    let request = request();

    let controller_event =
        ControllerEvent::new(kernel(), controller.clone(), request, Some(MAIN_REQUEST));

    let event = ControllerArgumentsEvent::new(
        kernel(),
        controller_event.clone(),
        vec![Value::string("test")],
        self::request(),
        Some(MAIN_REQUEST),
    );

    let expected = PhpArray::list([bar("class"), bar("method")]);
    let declared = equals(
        &Value::Array(expected),
        &Value::Array(event.get_attributes(Some(BAR))),
    );

    // When setting attributes, provide as flat list
    let flat_attributes = PhpArray::list([bar("class"), bar("method"), bar("foo")]);
    event.set_controller(controller, Some(flat_attributes));

    let expected_after_set = PhpArray::list([bar("class"), bar("method"), bar("foo")]);
    assert_eq!(
        (
            declared,
            equals(
                &Value::Array(expected_after_set),
                &Value::Array(event.get_attributes(Some(BAR)))
            ),
            same(
                &controller_event.get_attributes(Some(BAR)),
                &event.get_attributes(Some(BAR))
            ),
        ),
        (true, true, true)
    );
}

#[test]
fn testEvaluateWithClosureUsesNamedArguments() {
    let request = request();
    let controller_event = ControllerEvent::new(
        kernel(),
        action(&attribute_controller()),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let event = ControllerArgumentsEvent::new(
        kernel(),
        controller_event,
        vec![Value::string("value")],
        request.clone(),
        Some(MAIN_REQUEST),
    );

    let received: Arc<Mutex<Vec<Value>>> = Arc::default();
    let seen = Arc::clone(&received);
    let closure = Closure::object(move |arguments| {
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = arguments.to_vec();
        Value::string("ok")
    });

    let result = event.evaluate(&closure, None).unwrap();
    let received = received
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        (
            result,
            received.first().cloned(),
            received
                .get(1)
                .and_then(as_request)
                .is_some_and(|r| r.same(&request)),
            is_a(received.get(2), ATTRIBUTE_CONTROLLER),
        ),
        (
            Value::string("ok"),
            Some(Value::Array(php_array! { "baz" => "value" })),
            true,
            true
        )
    );
}

#[test]
fn testEvaluateWithExpressionDelegatesToExpressionLanguage() {
    let request = request();
    let object = attribute_controller();
    let controller_event = ControllerEvent::new(
        kernel(),
        action(&object),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let event = ControllerArgumentsEvent::new(
        kernel(),
        controller_event,
        vec![Value::string("value")],
        request.clone(),
        Some(MAIN_REQUEST),
    );

    let expression_language = MockExpressionLanguage::new(Value::string("value"));

    let result = event
        .evaluate(
            &Expression::object("args[\"baz\"]"),
            Some(&expression_language),
        )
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

//! ControllerEventTest.php at symfony/http-kernel v8.2.2. Names, cases
//! and assertions are PHPUnit's. PHP reflects the controller for its
//! attributes; here each controller of `provideGetAttributes` declares
//! the attributes the reflection finds (`#[Bar('class')]` on the class,
//! `#[Bar('method'), Baz]` on `__invoke()` or the closure).
//!
//! Upstream: symfony/http-kernel Tests/Event/ControllerEventTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::controller::{
    Controller, ControllerResolverInterface, ControllerResult, as_request,
};
use php2rs_rustfony_http_kernel::controller_resolver::{
    ClassRegistry, ClosureObject, ControllerResolver,
};
use php2rs_rustfony_http_kernel::event::ControllerEvent;
use php2rs_rustfony_http_kernel::exception::{instance_of, message_of};
use rstest::rstest;
use symfony_expression_language::expression::Expression;

use crate::event_fixtures::{
    ATTRIBUTE_CONTROLLER, BAR, BAZ, MAIN_REQUEST, MockExpressionLanguage, action,
    attribute_controller, bar, baz, called_once_with, controller, empty_closure, equals, is_a,
    kernel, method_callable, request,
};

/// The controllers of `provideGetAttributes()`.
fn provided(case: &str) -> Controller {
    let object = attribute_controller();
    match case {
        // [new AttributeController(), '__invoke']
        "array" => controller(method_callable(&object, "__invoke"), true),
        // new AttributeController()
        "invokable" => controller(object, true),
        // (new AttributeController())->__invoke(...) and
        // #[Bar('class'), Bar('method'), Baz] static function () {}
        _ => controller(Closure::object(|_| Value::Null), true),
    }
}

fn event(controller: Controller) -> ControllerEvent {
    ControllerEvent::new(kernel(), controller, request(), Some(MAIN_REQUEST))
}

#[rstest]
#[case::array("array")]
#[case::invokable("invokable")]
#[case::first_class_callable("first_class_callable")]
#[case::closure("closure")]
fn testGetAttributes(#[case] case: &str) {
    let event = event(provided(case));

    let mut expected = PhpArray::new();
    expected.insert(
        BAR,
        Value::Array(PhpArray::list([bar("class"), bar("method")])),
    );
    expected.insert(BAZ, Value::Array(PhpArray::list([baz()])));

    assert!(equals(
        &Value::Array(expected),
        &Value::Array(event.get_attributes(None))
    ));
}

#[rstest]
#[case::array("array")]
#[case::invokable("invokable")]
#[case::first_class_callable("first_class_callable")]
#[case::closure("closure")]
fn testGetAttributesByClassName(#[case] case: &str) {
    let event = event(provided(case));

    let expected = PhpArray::list([bar("class"), bar("method")]);

    assert!(equals(
        &Value::Array(expected),
        &Value::Array(event.get_attributes(Some(BAR)))
    ));
}

#[rstest]
#[case::array("array")]
#[case::invokable("invokable")]
#[case::first_class_callable("first_class_callable")]
#[case::closure("closure")]
fn testGetAttributesByInvalidClassName(#[case] case: &str) {
    let event = event(provided(case));

    assert_eq!(PhpArray::new(), event.get_attributes(Some("stdClass")));
}

#[test]
fn testGetAttributesOfClosureCalledThroughInvoke() {
    // [#[Bar('closure')] static fn () => null, '__invoke']
    let closure = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_attributes([bar("closure")]);
    let closure = Value::new_object(ClosureObject::anonymous(closure, Vec::<String>::new()));
    let request = request();
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_controller", method_callable(&closure, "__invoke"));
    });
    let controller = ControllerResolver::new(Arc::new(ClassRegistry::new()), None)
        .get_controller(&request)
        .unwrap()
        .unwrap();

    let expected = php_array! { BAR => PhpArray::list([bar("closure")]) };

    assert!(equals(
        &Value::Array(expected),
        &Value::Array(event(controller).get_attributes(None))
    ));
}

#[test]
fn testControllerAttributesAreStoredInRequestAttributes() {
    let request = request();
    let controller = provided("array");
    let event = ControllerEvent::new(kernel(), controller, request.clone(), Some(MAIN_REQUEST));

    // Initially, no controller attributes should be in request
    let before = request.with(|r| r.attributes().has("_controller_attributes"));

    // After calling getAttributes(), they should be stored in request attributes
    let attributes = event.get_attributes(None);

    let stored = request.with(|r| r.attributes().get("_controller_attributes", Value::Null));
    assert_eq!(
        (
            before,
            request.with(|r| r.attributes().has("_controller_attributes")),
            matches!(&stored, Value::Array(a) if a.len() == 3),
            attributes.get(&BAR.into()).is_some(),
        ),
        (false, true, true, true)
    );
}

#[test]
fn testSetControllerWithAttributesStoresInRequest() {
    let request = request();
    let controller = provided("array");
    let event = ControllerEvent::new(
        kernel(),
        controller.clone(),
        request.clone(),
        Some(MAIN_REQUEST),
    );

    // Provide attributes as flat list
    let custom_attributes = PhpArray::list([bar("custom")]);

    event.set_controller(controller, Some(custom_attributes));

    let stored = request.with(|r| r.attributes().get("_controller_attributes", Value::Null));
    assert!(matches!(&stored, Value::Array(a)
        if a.len() == 1 && is_a(a.get(&0.into()), BAR)));
}

#[test]
fn testSetControllerWithGroupedAttributesConvertsToFlat() {
    let request = request();
    let controller = provided("array");
    let event = ControllerEvent::new(
        kernel(),
        controller.clone(),
        request.clone(),
        Some(MAIN_REQUEST),
    );

    let mut grouped_attributes = PhpArray::new();
    grouped_attributes.insert(BAR, Value::Array(PhpArray::list([bar("custom")])));

    event.set_controller(controller, Some(grouped_attributes));

    let stored = request.with(|r| r.attributes().get("_controller_attributes", Value::Null));
    assert!(matches!(&stored, Value::Array(a)
        if a.len() == 1 && is_a(a.get(&0.into()), BAR)));
}

#[test]
fn testSetControllerWithoutAttributesRemovesFromRequestWhenControllerChanges() {
    let request = request();
    let controller1 = provided("array");
    let controller2 = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_callable(Closure::object(|_| Value::Null));
    let event = ControllerEvent::new(
        kernel(),
        controller1.clone(),
        request.clone(),
        Some(MAIN_REQUEST),
    );

    // First set some attributes
    let custom_attributes = PhpArray::list([bar("custom")]);
    event.set_controller(controller1, Some(custom_attributes.clone()));
    let set = equals(
        &Value::Array(custom_attributes),
        &request.with(|r| r.attributes().get("_controller_attributes", Value::Null)),
    );

    // Then set different controller without attributes - should remove attributes
    event.set_controller(controller2, None);
    assert_eq!(
        (
            set,
            request.with(|r| r.attributes().has("_controller_attributes"))
        ),
        (true, false)
    );
}

#[test]
fn testEvaluateWithClosureUsesArgsRequestAndController() {
    let request = request();
    let event = ControllerEvent::new(
        kernel(),
        action(&attribute_controller()),
        request,
        Some(MAIN_REQUEST),
    );

    let received: Arc<Mutex<Vec<Value>>> = Arc::default();
    let seen = Arc::clone(&received);
    let closure = Closure::object(move |arguments| {
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = arguments.to_vec();
        Value::string("ok")
    });

    let result = event
        .evaluate(&closure, None, php_array! { "baz" => "value" })
        .unwrap();
    let received = received
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        (
            result,
            received.first().cloned(),
            received.get(1).and_then(as_request).is_some(),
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
fn testEvaluateWithExpressionUsesExpressionLanguage() {
    let request = request();
    let object = attribute_controller();
    let event = ControllerEvent::new(
        kernel(),
        action(&object),
        request.clone(),
        Some(MAIN_REQUEST),
    );

    let expression_language = MockExpressionLanguage::new(Value::string("value"));

    let result = event
        .evaluate(
            &Expression::object("args[\"baz\"]"),
            Some(&expression_language),
            php_array! { "baz" => "value" },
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

#[test]
fn testEvaluateWithExpressionRequiresExpressionLanguage() {
    let event = event(empty_closure());

    let e = event
        .evaluate(
            &Expression::object("args[\"foo\"]"),
            None,
            php_array! { "foo" => "bar" },
        )
        .unwrap_err();
    assert_eq!(
        (instance_of(e.as_ref(), "LogicException"), message_of(e.as_ref())),
        (
            true,
            "Cannot evaluate Expression for controllers since no ExpressionLanguage service was configured.".into()
        )
    );
}

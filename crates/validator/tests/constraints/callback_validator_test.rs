//! Port of CallbackValidatorTest.php and its fixture classes.
//!
//! Upstream: symfony/validator Tests/Constraints/CallbackValidatorTest.php

use std::sync::{Arc, Mutex, Once, PoisonError};

use php_value::reflection::{Binding, ClassInfo, MethodInfo};
use php_value::{PhpArray, Value};
use symfony_type_info::class_table::{self, ClassKind};
use symfony_validator::constraint::{Target, Targets};
use symfony_validator::constraints::Common;
use symfony_validator::constraints::callback::{
    Callback, CallbackTarget, CallbackValidator, register_method,
};
use symfony_validator::test::ConstraintValidatorTestCase;

use crate::class_def::ClassDef;
use crate::common::std_class;

const NS: &str = "Symfony\\Component\\Validator\\Tests\\Constraints\\";

fn class(short: &str) -> String {
    format!("{NS}{short}")
}

fn parameters(value: &str) -> PhpArray {
    let mut parameters = PhpArray::new();
    parameters.insert("{{ value }}", Value::string(value));
    parameters
}

static DECLARED: Once = Once::new();

/// `CallbackValidatorTest_Class` and `CallbackValidatorTest_Object`.
fn declare() {
    DECLARED.call_once(|| {
        let callback_class = class("CallbackValidatorTest_Class");
        let mut info = ClassInfo::new(&callback_class);
        info.methods.push(MethodInfo {
            class: callback_class.clone(),
            binding: Binding::Static,
            ..MethodInfo::new("validateCallback")
        });
        class_table::declare(info, ClassKind::Class);
        register_method(&callback_class, "validateCallback", |_, context, _| {
            context.add_violation("Callback message", parameters("foobar"))
        });

        let object_class = class("CallbackValidatorTest_Object");
        let mut info = ClassInfo::new(&object_class);
        info.methods.push(MethodInfo {
            class: object_class.clone(),
            ..MethodInfo::new("validate")
        });
        info.methods.push(MethodInfo {
            class: object_class.clone(),
            binding: Binding::Static,
            ..MethodInfo::new("validateStatic")
        });
        class_table::declare(info, ClassKind::Class);
        register_method(&object_class, "validate", |_, context, _| {
            context.add_violation("My message", parameters("foobar"))
        });
        register_method(&object_class, "validateStatic", |_, context, _| {
            context.add_violation("Static message", parameters("baz"))
        });
    });
}

/// `new CallbackValidatorTest_Object()`.
fn object() -> Value {
    declare();
    ClassDef::of(&class("CallbackValidatorTest_Object"))
        .value(&[])
        .unwrap_or_default()
}

fn test_case() -> ConstraintValidatorTestCase {
    declare();
    ConstraintValidatorTestCase::new(|| Arc::new(CallbackValidator))
}

fn callback(target: CallbackTarget) -> Callback {
    Callback::new(target, Common::default())
}

fn closure() -> CallbackTarget {
    CallbackTarget::closure(|_, context, _| {
        context.add_violation("My message", parameters("foobar"))
    })
}

#[test]
fn testNullIsValid() {
    let mut test = test_case();
    test.validate(&Value::Null, &callback(CallbackTarget::None))
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testSingleMethod() {
    let mut test = test_case();
    let constraint = callback(CallbackTarget::Method("validate".to_owned()));
    test.validate(&object(), &constraint).unwrap();
    test.build_violation("My message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testSingleMethodExplicitName() {
    let mut test = test_case();
    let constraint = callback(CallbackTarget::Method("validate".to_owned()));
    test.validate(&object(), &constraint).unwrap();
    test.build_violation("My message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testSingleStaticMethod() {
    let mut test = test_case();
    let constraint = callback(CallbackTarget::Method("validateStatic".to_owned()));
    test.validate(&object(), &constraint).unwrap();
    test.build_violation("Static message")
        .set_parameter("{{ value }}", "baz")
        .assert_raised();
}

#[test]
fn testClosure() {
    let mut test = test_case();
    test.validate(&object(), &callback(closure())).unwrap();
    test.build_violation("My message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testClosureNullObject() {
    let mut test = test_case();
    test.validate(&Value::Null, &callback(closure())).unwrap();
    test.build_violation("My message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testClosureExplicitName() {
    let mut test = test_case();
    test.validate(&object(), &callback(closure())).unwrap();
    test.build_violation("My message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testArrayCallable() {
    let mut test = test_case();
    let constraint = callback(CallbackTarget::array(
        &class("CallbackValidatorTest_Class"),
        "validateCallback",
    ));
    test.validate(&object(), &constraint).unwrap();
    test.build_violation("Callback message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testArrayCallableNullObject() {
    let mut test = test_case();
    let constraint = callback(CallbackTarget::array(
        &class("CallbackValidatorTest_Class"),
        "validateCallback",
    ));
    test.validate(&Value::Null, &constraint).unwrap();
    test.build_violation("Callback message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testArrayCallableExplicitName() {
    let mut test = test_case();
    let constraint = callback(CallbackTarget::array(
        &class("CallbackValidatorTest_Class"),
        "validateCallback",
    ));
    test.validate(&object(), &constraint).unwrap();
    test.build_violation("Callback message")
        .set_parameter("{{ value }}", "foobar")
        .assert_raised();
}

#[test]
fn testConstraintGetTargets() {
    let constraint = callback(CallbackTarget::Method("strtolower".to_owned()));
    let targets = Targets::List(vec![Target::Class, Target::Property]);

    assert_eq!(
        symfony_validator::Constraint::get_targets(&constraint),
        targets
    );
}

// Should succeed. Needed when defining constraints as attributes.
#[test]
fn testNoConstructorArguments() {
    let constraint = callback(CallbackTarget::None);

    assert_eq!(
        symfony_validator::Constraint::get_targets(&constraint),
        Targets::List(vec![Target::Class, Target::Property])
    );
}

#[test]
fn testAttributeInvocationSingleValued() {
    let constraint = callback(CallbackTarget::Method("validateStatic".to_owned()));

    assert_eq!(
        callback(CallbackTarget::Method("validateStatic".to_owned())),
        constraint
    );
}

#[test]
fn testAttributeInvocationMultiValued() {
    let constraint = callback(CallbackTarget::array(
        &class("CallbackValidatorTest_Class"),
        "validateCallback",
    ));

    assert_eq!(
        callback(CallbackTarget::array(
            &class("CallbackValidatorTest_Class"),
            "validateCallback"
        )),
        constraint
    );
}

#[test]
fn testPayloadIsPassedToCallback() {
    let object = std_class();
    let payload_copy = Arc::new(Mutex::new(Value::string("Replace me!")));
    let copy = payload_copy.clone();
    let callback_target = CallbackTarget::closure(move |_, _, payload| {
        *copy.lock().unwrap_or_else(PoisonError::into_inner) = payload.clone();
        Ok(())
    });
    let read = || {
        payload_copy
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    };
    let reset = || {
        *payload_copy.lock().unwrap_or_else(PoisonError::into_inner) = Value::string("Replace me!");
    };

    let mut test = test_case();
    let constraint = Callback::new(
        callback_target.clone(),
        Common {
            payload: Value::string("Hello world!"),
            ..Common::default()
        },
    );
    test.validate(&object, &constraint).unwrap();
    assert_eq!(read(), Value::string("Hello world!"));

    reset();
    let constraint = Callback::new(
        callback_target.clone(),
        Common {
            payload: Value::string("Hello world!"),
            ..Common::default()
        },
    );
    test.validate(&object, &constraint).unwrap();
    assert_eq!(read(), Value::string("Hello world!"));

    reset();
    let constraint = Callback::new(callback_target, Common::default());
    test.validate(&object, &constraint).unwrap();
    assert_eq!(read(), Value::Null);
}

//! Port of CallbackValidatorTest.php and its fixture classes.
//!
//! Upstream: symfony/validator Tests/Constraints/CallbackValidatorTest.php

use std::sync::{Arc, Mutex, Once, PoisonError};

use php2rs_compatibility_tools::value::reflection::{Binding, ClassInfo, MethodInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraint::{Target, Targets};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::callback::{
    Callback, CallbackResult, CallbackTarget, CallbackValidator, register_method,
};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::MetadataRef;
use php2rs_rustfony_validator::mapping::member_metadata::MemberMetadata;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use symfony_type_info::class_table::{self, ClassKind};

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
        info.methods.push(MethodInfo {
            class: object_class.clone(),
            ..MethodInfo::new("isNeverSatisfied")
        });
        info.properties.push(PropertyInfo {
            class: object_class.clone(),
            ..PropertyInfo::new("data")
        });
        class_table::declare(info, ClassKind::Class);
        register_method(&object_class, "isNeverSatisfied", |_, _, _| Ok(false));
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
        php2rs_rustfony_validator::Constraint::get_targets(&constraint),
        targets
    );
}

// Should succeed. Needed when defining constraints as attributes.
#[test]
fn testNoConstructorArguments() {
    let constraint = callback(CallbackTarget::None);

    assert_eq!(
        php2rs_rustfony_validator::Constraint::get_targets(&constraint),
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

/// `new Callback($closure, message: $message)`.
fn returning<R: CallbackResult + Clone + Send + Sync + 'static>(
    result: R,
    message: Option<&str>,
) -> Callback {
    callback(CallbackTarget::closure(move |_, _, _| Ok(result.clone())))
        .with_message(message.map(str::to_owned))
}

#[test]
fn testMessageDefaultAndCustomValues() {
    let constraint = returning(true, None);
    assert_eq!(constraint.message, None);

    let constraint = returning(true, Some("myMessage"));
    assert_eq!(constraint.message.as_deref(), Some("myMessage"));
}

/// `static fn ($value): bool => $expected === $value`.
fn is_same(expected: &'static str) -> Callback {
    callback(CallbackTarget::closure(move |value, _, _| {
        Ok(value.identical(&Value::from(expected)))
    }))
    .with_message(Some("myMessage".to_owned()))
}

#[test]
fn testSatisfiedClosure() {
    let mut test = test_case();
    test.validate(&Value::from("foobar"), &is_same("foobar"))
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testNotSatisfiedClosure() {
    let mut test = test_case();
    test.validate(&Value::from("foobar"), &is_same("other"))
        .unwrap();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"foobar\"")
        .set_code(Callback::NOT_SATISFIED_ERROR)
        .assert_raised();
}

#[test]
fn testReturnValueIsIgnoredWhenNoMessageIsConfigured() {
    let mut test = test_case();
    test.validate(&Value::from("foobar"), &returning(false, None))
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testNotSatisfiedClosureWithCustomMessage() {
    let mut test = test_case();
    test.validate(&Value::Int(42), &returning(false, Some("myMessage")))
        .unwrap();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "42")
        .set_code(Callback::NOT_SATISFIED_ERROR)
        .assert_raised();
}

#[test]
fn testClosureCanUseTheObjectOfTheContext() {
    let mut properties = PhpArray::new();
    properties.insert("min", Value::Int(10));
    let object: php2rs_compatibility_tools::value::Object =
        Arc::new(php2rs_compatibility_tools::value::object::StdClass::from_array(properties));
    // $value >= $context->getObject()->min
    let constraint = callback(CallbackTarget::closure(|value, context, _| {
        let min = context
            .get_object()
            .and_then(|object| object.property(b"min"))
            .unwrap_or_default();
        Ok(php2rs_compatibility_tools::value::ops::compare(value, &min).is_ge())
    }))
    .with_message(Some("This value is not valid.".to_owned()));

    let mut test = test_case();
    test.set_object(Some(object), None);

    test.validate(&Value::Int(15), &constraint).unwrap();
    test.assert_no_violation();

    test.validate(&Value::Int(5), &constraint).unwrap();
    test.build_violation("This value is not valid.")
        .set_parameter("{{ value }}", "5")
        .set_code(Callback::NOT_SATISFIED_ERROR)
        .assert_raised();
}

#[test]
fn testNotSatisfiedMethod() {
    let mut test = test_case();
    let constraint = callback(CallbackTarget::Method("isNeverSatisfied".to_owned()))
        .with_message(Some("myMessage".to_owned()));
    test.validate(&object(), &constraint).unwrap();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "object")
        .set_code(Callback::NOT_SATISFIED_ERROR)
        .assert_raised();
}

/// `static fn () => 0` with the message `myMessage` gives `message`.
fn assert_non_boolean_is_rejected(test: &mut ConstraintValidatorTestCase, message: &str) {
    let result = test.validate(&std_class(), &returning(Value::Int(0), Some("myMessage")));
    let Err(error) = result else {
        panic!("expected a ConstraintDefinitionException");
    };
    assert_eq!(error.class, Class::ConstraintDefinition);
    assert_eq!(error.message, message);
}

#[test]
fn testNonBooleanReturnIsRejectedWhenMessageIsSet() {
    assert_non_boolean_is_rejected(
        &mut test_case(),
        "The callback targeted by the Callback constraint on \"property.path\" must return a boolean when the \"message\" option is set, \"int\" returned.",
    );
}

#[test]
fn testNonBooleanReturnNamesTheOffendingProperty() {
    let mut test = test_case();
    // setProperty(new CallbackValidatorTest_Object(), 'data')
    let Value::Object(object) = object() else {
        panic!("an object");
    };
    let metadata: MetadataRef =
        Arc::new(MemberMetadata::property(&class("CallbackValidatorTest_Object"), "data").unwrap());
    test.set_object(Some(object), Some(metadata));
    assert_non_boolean_is_rejected(
        &mut test,
        &format!(
            "The callback targeted by the Callback constraint on \"{}::$data\" must return a boolean when the \"message\" option is set, \"int\" returned.",
            class("CallbackValidatorTest_Object")
        ),
    );
}

#[test]
fn testNonBooleanReturnIsIgnoredWhenMessageIsNotSet() {
    let mut test = test_case();
    test.validate(&std_class(), &returning(Value::Int(0), None))
        .unwrap();
    test.assert_no_violation();
}

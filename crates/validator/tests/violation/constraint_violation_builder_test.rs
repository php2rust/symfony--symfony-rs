//! Port of ConstraintViolationBuilderTest.php.
//!
//! Upstream: symfony/validator Tests/Violation/ConstraintViolationBuilderTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_validator::constraint_violation::{ConstraintViolation, Message};
use php2rs_rustfony_validator::constraint_violation_list::ConstraintViolationList;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::violation::constraint_violation_builder::{
    ConstraintViolationBuilder, TranslationDomain,
};
use symfony_translation_contracts::{TranslatorInterface, TranslatorTrait};

use crate::common::shared;

const MESSAGE_TEMPLATE: &str = "%value% is invalid";

fn root() -> Value {
    let mut data = PhpArray::new();
    data.insert("foo", Value::from("bar"));
    data.insert("baz", Value::from("foobar"));
    let mut root = PhpArray::new();
    root.insert("data", Value::Array(data));
    Value::Array(root)
}

/// `setUp()`'s builder on `violations`, with symfony/translation's
/// `IdentityTranslator` (which uses `TranslatorTrait`).
fn builder<'a>(
    violations: &'a mut ConstraintViolationList,
    translator: &'a dyn TranslatorInterface,
) -> ConstraintViolationBuilder<'a> {
    ConstraintViolationBuilder::new(
        violations,
        Some(shared(Valid::default())),
        MESSAGE_TEMPLATE,
        PhpArray::new(),
        root(),
        Some("data"),
        Value::from("foo"),
        translator,
        TranslationDomain::Default,
    )
}

fn expected(property_path: &str, code: Option<&str>, cause: Value) -> ConstraintViolation {
    ConstraintViolation::new(
        MESSAGE_TEMPLATE,
        Some(PhpString::from(MESSAGE_TEMPLATE)),
        PhpArray::new(),
        root(),
        Some(property_path.to_owned()),
        Value::from("foo"),
    )
    .with_code(code.map(str::to_owned))
    .with_constraint(Some(shared(Valid::default())))
    .with_cause(cause)
}

/// `assertViolationEquals()`.
fn assert_violation_equals(violations: &ConstraintViolationList, expected: &ConstraintViolation) {
    assert_eq!(violations.count(), 1);
    let Some(violation) = violations.iter().next() else {
        return;
    };
    assert_eq!(expected.get_message(), violation.get_message());
    assert_eq!(
        expected.get_message_template(),
        violation.get_message_template()
    );
    assert_eq!(expected.get_parameters(), violation.get_parameters());
    assert_eq!(expected.get_plural(), violation.get_plural());
    assert_eq!(expected.get_root(), violation.get_root());
    assert_eq!(expected.get_property_path(), violation.get_property_path());
    assert_eq!(expected.get_invalid_value(), violation.get_invalid_value());
    assert_eq!(expected.get_code(), violation.get_code());
    assert!(
        expected
            .get_constraint()
            .zip(violation.get_constraint())
            .is_some_and(|(a, b)| a.constraint_eq(&**b))
    );
    assert_eq!(expected.get_cause(), violation.get_cause());
}

#[test]
fn testAddViolation() {
    let mut violations = ConstraintViolationList::new();
    let translator = TranslatorTrait::new();
    builder(&mut violations, &translator)
        .add_violation()
        .unwrap();
    assert_violation_equals(&violations, &expected("data", None, Value::Null));
}

#[test]
fn testAppendPropertyPath() {
    let mut violations = ConstraintViolationList::new();
    let translator = TranslatorTrait::new();
    builder(&mut violations, &translator)
        .at_path("foo")
        .add_violation()
        .unwrap();
    assert_violation_equals(&violations, &expected("data.foo", None, Value::Null));
}

#[test]
fn testAppendMultiplePropertyPaths() {
    let mut violations = ConstraintViolationList::new();
    let translator = TranslatorTrait::new();
    builder(&mut violations, &translator)
        .at_path("foo")
        .at_path("bar")
        .add_violation()
        .unwrap();
    assert_violation_equals(&violations, &expected("data.foo.bar", None, Value::Null));
}

#[test]
fn testCodeCanBeSet() {
    let mut violations = ConstraintViolationList::new();
    let translator = TranslatorTrait::new();
    builder(&mut violations, &translator)
        .set_code("5")
        .add_violation()
        .unwrap();
    assert_violation_equals(&violations, &expected("data", Some("5"), Value::Null));
}

#[test]
fn testCauseCanBeSet() {
    let cause = Value::new_object(
        php2rs_compatibility_tools::value::object::GenericObject::new(
            "LogicException",
            PhpArray::new(),
        ),
    );
    let mut violations = ConstraintViolationList::new();
    let translator = TranslatorTrait::new();
    builder(&mut violations, &translator)
        .set_cause(cause.clone())
        .add_violation()
        .unwrap();
    assert_violation_equals(&violations, &expected("data", None, cause));
}

/// A translator mock that counts its `trans()` calls.
#[derive(Default)]
struct CountingTranslator(Arc<Mutex<usize>>);

impl TranslatorInterface for CountingTranslator {
    fn trans(
        &self,
        _id: Option<&[u8]>,
        _parameters: &PhpArray,
        _domain: Option<&str>,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Ok(PhpString::from(""))
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

#[test]
fn testTranslationDomainFalse() {
    let translator = CountingTranslator::default();
    let mut violations = ConstraintViolationList::new();
    {
        let mut builder = builder(&mut violations, &translator);
        builder.add_and_keep().unwrap();
        let mut builder = builder.disable_translation();
        builder.add_and_keep().unwrap();
    }
    // expects(self::once())->method('trans')
    assert_eq!(*translator.0.lock().unwrap(), 1);
    assert_eq!(
        violations.get(1).unwrap().get_message(),
        &Message::from(MESSAGE_TEMPLATE)
    );
}

#[test]
#[expect(clippy::approx_constant, reason = "upstream's value")]
fn testNonStringParametersAreSupported() {
    let date = Value::new_object(
        php2rs_compatibility_tools::date::DateTimeImmutable::new("2024-01-01", None).unwrap(),
    );
    let translator = CountingTranslator::default();
    let mut violations = ConstraintViolationList::new();
    builder(&mut violations, &translator)
        .set_parameter("%string%", "foo")
        .set_parameter("%int%", 42_i64)
        .set_parameter("%float%", 3.14_f64)
        .set_parameter("%date%", date.clone())
        .add_violation()
        .unwrap();

    // expects(self::once())->method('trans')
    assert_eq!(*translator.0.lock().unwrap(), 1);

    let mut expected = PhpArray::new();
    expected.insert("%string%", Value::from("foo"));
    expected.insert("%int%", Value::Int(42));
    expected.insert("%float%", Value::Float(3.14));
    expected.insert("%date%", date);
    assert!(
        Value::Array(violations.get(0).unwrap().get_parameters().clone())
            .identical(&Value::Array(expected))
    );
}

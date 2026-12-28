//! Port of ExpressionTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/ExpressionTest.php

use php2rs_rustfony_validator::constraints::expression::{Expression, ExpressionOptions};
use php2rs_rustfony_validator::exception::Class;

#[test]
fn testMissingPattern() {
    let error = Expression::new(ExpressionOptions::default()).err();
    assert!(matches!(
        error.as_ref().map(|error| &error.class),
        Some(Class::MissingOptions(options)) if options == &["expression".to_owned()]
    ));
    assert_eq!(
        error.map(|error| error.message),
        Some(format!(
            "The options \"expression\" must be set for constraint \"{}\".",
            Expression::CLASS
        ))
    );
}

#[test]
fn testAttributes() {
    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use php2rs_rustfony_validator::constraints::expression::ExpressionSource;

    use crate::common::{attached_data, default_groups, load_attributes, property_constraint};

    let source = |expression: &Expression| match &expression.expression {
        ExpressionSource::String(text) => text.to_string_lossy().into_owned(),
        ExpressionSource::Object(_) => String::new(),
    };
    let metadata = load_attributes("ExpressionDummy");

    let a: Expression = property_constraint(&metadata, "a");
    assert_eq!(source(&a), "value == \"1\"");
    assert_eq!(a.values, PhpArray::new());
    assert!(a.negate);

    let b: Expression = property_constraint(&metadata, "b");
    assert_eq!(source(&b), "value == \"1\"");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("ExpressionDummy"));
    assert!(b.negate);

    let c: Expression = property_constraint(&metadata, "c");
    assert_eq!(source(&c), "value == someVariable");
    let mut values = PhpArray::new();
    values.insert("someVariable", Value::Int(42));
    assert_eq!(c.values, values);
    assert_eq!(c.base.groups(), ["foo"]);
    assert_eq!(c.base.payload, attached_data());
    assert!(!c.negate);
}

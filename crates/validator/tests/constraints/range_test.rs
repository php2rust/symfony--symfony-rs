//! Port of RangeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/RangeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::exception::{Class, Error};

fn new_range(options: RangeOptions) -> Error {
    match Range::new(options) {
        Ok(range) => panic!("expected an exception, got {range:?}"),
        Err(error) => error,
    }
}

fn text(value: &str) -> Value {
    Value::from(value)
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn message(value: &str) -> Option<String> {
    Some(value.to_owned())
}

#[test]
fn testThrowsConstraintExceptionIfBothMinLimitAndPropertyPathNamed() {
    let error = new_range(RangeOptions {
        min: text("min"),
        min_property_path: message("minPropertyPath"),
        ..RangeOptions::default()
    });
    assert!(matches!(error.class, Class::ConstraintDefinition));
    assert!(error.message.contains(
        "requires only one of the \"min\" or \"minPropertyPath\" options to be set, not both."
    ));
}

#[test]
fn testThrowsConstraintExceptionIfBothMaxLimitAndPropertyPathNamed() {
    let error = new_range(RangeOptions {
        max: text("max"),
        max_property_path: message("maxPropertyPath"),
        ..RangeOptions::default()
    });
    assert!(matches!(error.class, Class::ConstraintDefinition));
    assert!(error.message.contains(
        "requires only one of the \"max\" or \"maxPropertyPath\" options to be set, not both."
    ));
}

#[test]
fn testThrowsConstraintExceptionIfNoLimitNorPropertyPath() {
    let error = new_range(RangeOptions::default());
    assert!(matches!(error.class, Class::MissingOptions(_)));
    assert!(error.message.contains(
        "Either option \"min\", \"minPropertyPath\", \"max\" or \"maxPropertyPath\" must be given"
    ));
}

const BOTH_MESSAGES: &str = "can not use \"minMessage\" and \"maxMessage\" when the \"min\" and \"max\" options are both set. Use \"notInRangeMessage\" instead.";

fn assert_both_messages_refused(min_message: Option<String>, max_message: Option<String>) {
    let error = new_range(RangeOptions {
        min: text("min"),
        max: text("max"),
        min_message,
        max_message,
        ..RangeOptions::default()
    });
    assert!(matches!(error.class, Class::ConstraintDefinition));
    assert!(error.message.contains(BOTH_MESSAGES));
}

#[test]
fn testThrowsConstraintDefinitionExceptionIfBothMinAndMaxAndMinMessageAndMaxMessage() {
    assert_both_messages_refused(message("minMessage"), message("maxMessage"));
}

#[test]
fn testThrowsConstraintDefinitionExceptionIfBothMinAndMaxAndMinMessage() {
    assert_both_messages_refused(message("minMessage"), None);
}

#[test]
fn testThrowsConstraintDefinitionExceptionIfBothMinAndMaxAndMaxMessage() {
    assert_both_messages_refused(None, message("maxMessage"));
}

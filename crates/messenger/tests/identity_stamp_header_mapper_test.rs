//! Upstream: symfony/messenger Tests/Transport/Serialization/IdentityStampHeaderMapperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, CausationStamp, CorrelationStamp, MessageIdStamp, Stamp,
};
use php2rs_rustfony_messenger::transport::serialization::{
    IdentityStampHeaderMapper, StampHeaderMapperInterface as _,
};
use rstest::rstest;

use crate::support::{DUMMY_MESSAGE, dummy_message, std_class, string_array};

fn assert_stamps_equal(expected: &[Stamp], actual: &[Stamp]) {
    assert_eq!(expected.len(), actual.len());
    for (expected, actual) in expected.iter().zip(actual) {
        assert_eq!(expected.class(), actual.class());
        assert_eq!(expected.properties(), actual.properties());
    }
}

#[test]
fn testToHeaders() {
    let envelope = Envelope::new(
        dummy_message("Hello"),
        vec![
            Arc::new(MessageIdStamp::new("old-id")),
            Arc::new(MessageIdStamp::new("message-id")),
            Arc::new(CorrelationStamp::new("correlation-id")),
            Arc::new(CausationStamp::new("causation-id")),
            Arc::new(BusNameStamp::new("command.bus")),
        ],
    );

    assert_eq!(
        string_array(&[
            ("message_id", "message-id"),
            ("correlation_id", "correlation-id"),
            ("causation_id", "causation-id"),
        ]),
        IdentityStampHeaderMapper.to_headers(&envelope)
    );
}

#[test]
fn testToHeadersWithoutIdentityStamps() {
    let envelope = Envelope::new(dummy_message("Hello"), vec![]);

    assert_eq!(
        PhpArray::new(),
        IdentityStampHeaderMapper.to_headers(&envelope)
    );
}

#[test]
fn testToStamps() {
    let stamps = IdentityStampHeaderMapper.to_stamps(&string_array(&[
        ("type", DUMMY_MESSAGE),
        ("message_id", "message-id"),
        ("correlation_id", "correlation-id"),
        ("causation_id", "causation-id"),
    ]));

    assert_stamps_equal(
        &[
            Arc::new(MessageIdStamp::new("message-id")),
            Arc::new(CorrelationStamp::new("correlation-id")),
            Arc::new(CausationStamp::new("causation-id")),
        ],
        &stamps,
    );
}

#[test]
fn testToStampsCastsIntegers() {
    let stamps = IdentityStampHeaderMapper.to_stamps(&php_array!["message_id" => 42]);

    assert_stamps_equal(&[Arc::new(MessageIdStamp::new("42"))], &stamps);
}

#[rstest]
#[case::empty_string(Value::from(""))]
#[case::null(Value::Null)]
#[case::bool(Value::Bool(true))]
#[case::float(Value::Float(1.5))]
#[case::array(Value::Array(php_array!["id"]))]
#[case::object(Value::Object(std_class()))]
fn testToStampsIgnoresUnreadableValues(#[case] value: Value) {
    let stamps = IdentityStampHeaderMapper.to_stamps(&php_array![
        "message_id" => value.clone(),
        "correlation_id" => value.clone(),
        "causation_id" => value,
    ]);

    assert_stamps_equal(&[], &stamps);
}

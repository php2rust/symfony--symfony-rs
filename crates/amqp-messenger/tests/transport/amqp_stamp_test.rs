//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpStampTest.php.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpStampTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_amqp_messenger::ext_amqp::{
    AMQP_DURABLE, AMQP_MANDATORY, AMQP_NOPARAM, AmqpEnvelope,
};
use php2rs_rustfony_amqp_messenger::transport::AmqpStamp;

use crate::support::{list_of, map};

fn attribute(stamp: &AmqpStamp, key: &str) -> Value {
    stamp
        .get_attributes()
        .get(&Key::from(key))
        .cloned()
        .unwrap_or_else(|| panic!("no attribute {key}"))
}

fn has_attribute(stamp: &AmqpStamp, key: &str) -> bool {
    stamp.get_attributes().get(&Key::from(key)).is_some()
}

/// The stub envelope of `testCreateFromAmqpEnvelope()`.
fn envelope() -> AmqpEnvelope {
    AmqpEnvelope {
        routing_key: "routingkey".to_owned(),
        delivery_mode: 2,
        priority: 5,
        app_id: Some("appid".to_owned()),
        correlation_id: Some("foo".to_owned()),
        ..AmqpEnvelope::default()
    }
}

#[test]
fn testRoutingKeyOnly() {
    let stamp = AmqpStamp::new(
        Some("routing_key".to_owned()),
        AMQP_NOPARAM,
        PhpArray::new(),
    );
    assert_eq!(Some("routing_key"), stamp.get_routing_key());
    assert_eq!(AMQP_NOPARAM, stamp.get_flags());
    assert_eq!(&PhpArray::new(), stamp.get_attributes());
}

#[test]
fn testFlagsAndAttributes() {
    let stamp = AmqpStamp::new(
        None,
        AMQP_DURABLE,
        map(vec![("delivery_mode", Value::from("unknown"))]),
    );
    assert_eq!(None, stamp.get_routing_key());
    assert_eq!(AMQP_DURABLE, stamp.get_flags());
    assert_eq!(
        &map(vec![("delivery_mode", Value::from("unknown"))]),
        stamp.get_attributes()
    );
}

#[test]
fn testCreateFromAmqpEnvelope() {
    let amqp_envelope = envelope();

    let stamp = AmqpStamp::create_from_amqp_envelope(&amqp_envelope, None, None);

    assert_eq!(
        Some(amqp_envelope.get_routing_key()),
        stamp.get_routing_key()
    );
    assert_eq!(
        Value::Int(amqp_envelope.get_delivery_mode()),
        attribute(&stamp, "delivery_mode")
    );
    assert_eq!(
        Value::Int(amqp_envelope.get_priority()),
        attribute(&stamp, "priority")
    );
    assert_eq!(Value::from("appid"), attribute(&stamp, "app_id"));
    assert_eq!(Value::from("foo"), attribute(&stamp, "correlation_id"));
    assert_eq!(AMQP_NOPARAM, stamp.get_flags());
}

#[test]
fn testCreateFromAmqpEnvelopeDoesNotCopyZeroPriority() {
    let amqp_envelope = AmqpEnvelope::default();

    let stamp = AmqpStamp::create_from_amqp_envelope(&amqp_envelope, None, None);

    assert!(!has_attribute(&stamp, "priority"));
}

#[test]
fn testCreateFromAmqpEnvelopeKeepsPreviousZeroPriority() {
    let amqp_envelope = AmqpEnvelope::default();

    let previous_stamp = AmqpStamp::new(None, AMQP_NOPARAM, map(vec![("priority", Value::Int(0))]));

    let stamp = AmqpStamp::create_from_amqp_envelope(&amqp_envelope, Some(&previous_stamp), None);

    assert!(has_attribute(&stamp, "priority"));
    assert_eq!(Value::Int(0), attribute(&stamp, "priority"));
}

#[test]
fn testCreateFromAmqpEnvelopeOnlyKeepsAnExplicitUserId() {
    let amqp_envelope = AmqpEnvelope {
        user_id: Some("producer".to_owned()),
        ..AmqpEnvelope::default()
    };

    assert!(!has_attribute(
        &AmqpStamp::create_from_amqp_envelope(&amqp_envelope, None, None),
        "user_id"
    ));
    assert!(!has_attribute(
        &AmqpStamp::create_from_amqp_envelope(&amqp_envelope, None, Some("original_queue")),
        "user_id"
    ));

    let previous = AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![("user_id", Value::from("consumer"))]),
    );
    let stamp = AmqpStamp::create_from_amqp_envelope(&amqp_envelope, Some(&previous), None);
    assert_eq!(Value::from("consumer"), attribute(&stamp, "user_id"));
}

#[test]
fn testCreateFromAmqpEnvelopeDoesNotCopyTheCcHeader() {
    let amqp_envelope = AmqpEnvelope {
        headers: map(vec![
            ("CC", list_of(vec![Value::from("other_queue")])),
            ("x-some-header", Value::from("foo")),
        ]),
        ..AmqpEnvelope::default()
    };
    let expected = Value::Array(map(vec![("x-some-header", Value::from("foo"))]));

    assert_eq!(
        expected,
        attribute(
            &AmqpStamp::create_from_amqp_envelope(&amqp_envelope, None, None),
            "headers"
        )
    );
    assert_eq!(
        expected,
        attribute(
            &AmqpStamp::create_from_amqp_envelope(&amqp_envelope, None, Some("original_queue")),
            "headers"
        )
    );

    let explicit = map(vec![("CC", list_of(vec![Value::from("explicit_queue")]))]);
    let previous = AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![("headers", Value::Array(explicit.clone()))]),
    );
    let stamp = AmqpStamp::create_from_amqp_envelope(&amqp_envelope, Some(&previous), None);
    assert_eq!(Value::Array(explicit), attribute(&stamp, "headers"));
}

#[test]
fn testCreateFromAmqpEnvelopeWithPreviousStamp() {
    let amqp_envelope = envelope();

    let previous_stamp = AmqpStamp::new(
        Some("otherroutingkey".to_owned()),
        AMQP_MANDATORY,
        map(vec![
            ("priority", Value::Int(8)),
            ("correlation_id", Value::from("bar")),
        ]),
    );

    let stamp = AmqpStamp::create_from_amqp_envelope(&amqp_envelope, Some(&previous_stamp), None);

    assert_eq!(Some("otherroutingkey"), stamp.get_routing_key());
    assert_eq!(
        Value::Int(amqp_envelope.get_delivery_mode()),
        attribute(&stamp, "delivery_mode")
    );
    assert_eq!(Value::Int(8), attribute(&stamp, "priority"));
    assert_eq!(Value::from("appid"), attribute(&stamp, "app_id"));
    assert_eq!(Value::from("bar"), attribute(&stamp, "correlation_id"));
    assert_eq!(AMQP_MANDATORY, stamp.get_flags());
}

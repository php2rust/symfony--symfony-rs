//! The stamps that an outbox keeps, declared to the messenger serializers:
//! PHP's autoloader finds their classes when an `OutboxSender` restores
//! them. The sender and the transport call [`register_classes`].
//!
//! Upstream: none

use std::sync::Once;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_messenger::transport::serialization::classes::{
    declared, register_stamp, type_error, uninitialized,
};

use super::amazon_sqs_fair_queue_stamp::AmazonSqsFairQueueStamp;
use super::amazon_sqs_fifo_stamp::AmazonSqsFifoStamp;
use super::amazon_sqs_xray_trace_header_stamp::AmazonSqsXrayTraceHeaderStamp;

/// Declares the stamps of the bridge that an outbox keeps.
pub fn register_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_stamp(
            AmazonSqsFifoStamp::CLASS,
            AmazonSqsFifoStamp::from_properties,
        );
        register_stamp(
            AmazonSqsFairQueueStamp::CLASS,
            AmazonSqsFairQueueStamp::from_properties,
        );
        register_stamp(
            AmazonSqsXrayTraceHeaderStamp::CLASS,
            AmazonSqsXrayTraceHeaderStamp::from_properties,
        );
    });
}

fn property(properties: &PhpArray, class: &str, name: &str) -> Result<Value, Thrown> {
    declared(properties, class)
        .into_iter()
        .find_map(|(property, value)| (property == name).then_some(value))
        .ok_or_else(|| uninitialized(class, name))
}

/// The value of a `string` property.
pub(super) fn string(properties: &PhpArray, class: &str, name: &str) -> Result<String, Thrown> {
    match property(properties, class, name)? {
        Value::String(value) => Ok(value.to_string_lossy().into_owned()),
        value => Err(type_error(class, name, "string", &value)),
    }
}

/// The value of a `?string` property.
pub(super) fn nullable_string(
    properties: &PhpArray,
    class: &str,
    name: &str,
) -> Result<Option<String>, Thrown> {
    match property(properties, class, name)? {
        Value::Null => Ok(None),
        Value::String(value) => Ok(Some(value.to_string_lossy().into_owned())),
        value => Err(type_error(class, name, "?string", &value)),
    }
}

//! Port of Tests/Messenger/ScheduledStampTest.php.
//!
//! Upstream: symfony/scheduler Tests/Messenger/ScheduledStampTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_rustfony_scheduler::generator::MessageContext;
use php2rs_rustfony_scheduler::messenger::ScheduledStamp;
use php2rs_rustfony_scheduler::trigger::{
    CallbackTrigger, PeriodicalTrigger, SerializedTrigger, Trigger,
};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{Stamp, stamp_as};
use symfony_messenger::transport::serialization::classes::unserialize;
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface as _};

use crate::support::{date, std_class};

fn every_5_seconds() -> Trigger {
    Arc::new(PeriodicalTrigger::new(5, None, None).unwrap())
}

/// `unserialize($payload)->messageContext`.
fn context_of(payload: &[u8]) -> MessageContext {
    let value = unserialize(payload).unwrap().unwrap();
    let stamp = value
        .as_object()
        .unwrap()
        .downcast_ref::<ScheduledStamp>()
        .unwrap();
    stamp.message_context.clone()
}

#[test]
fn testSerializationKeepsTheContextAndDescribesTheTrigger() {
    let context = MessageContext::new(
        "default",
        "id",
        every_5_seconds(),
        date("2020-01-01T00:00:00Z"),
        Some(date("2020-01-01T00:00:05Z")),
    );

    let payload = serialize(&Value::new_object(ScheduledStamp::new(context)));
    let context = context_of(payload.as_bytes());

    assert_eq!("default", context.name);
    assert_eq!("id", context.id);
    assert_eq!(date("2020-01-01T00:00:00Z"), context.triggered_at);
    assert_eq!(Some(date("2020-01-01T00:00:05Z")), context.next_trigger_at);
    assert_eq!(SerializedTrigger::CLASS, context.trigger.class());
    assert_eq!("every 5 seconds", context.trigger.to_php_string());
}

#[test]
fn testItSurvivesATransportWhenTheTriggerHoldsAClosure() {
    let context = MessageContext::new(
        "default",
        "id",
        Arc::new(CallbackTrigger::new(|_| Ok(None), Some("nightly"))),
        DateTimeImmutable::now(),
        None,
    );
    let serializer = PhpSerializer::new();

    let stamp: Stamp = Arc::new(ScheduledStamp::new(context));
    let envelope = serializer
        .decode(
            &serializer
                .encode(&Envelope::new(std_class(), vec![stamp]))
                .unwrap(),
        )
        .unwrap();

    let stamp = envelope.last(ScheduledStamp::CLASS).unwrap();
    let context = &stamp_as::<ScheduledStamp>(&stamp).unwrap().message_context;
    assert_eq!("default", context.name);
    assert_eq!("nightly", context.trigger.to_php_string());
}

#[test]
fn testPayloadsWrittenBeforeTheTriggerWasDescribed() {
    let context = MessageContext::new(
        "default",
        "id",
        every_5_seconds(),
        DateTimeImmutable::now(),
        None,
    );
    let mut payload = format!(
        "O:{}:\"{}\":1:{{s:14:\"messageContext\";",
        ScheduledStamp::CLASS.len(),
        ScheduledStamp::CLASS
    )
    .into_bytes();
    let serialized = serialize(&Value::new_object(context));
    payload.extend_from_slice(serialized.as_bytes());
    payload.push(b'}');

    // the scheduler declares its classes when it makes a stamp or a transport
    php2rs_rustfony_scheduler::messenger::register_classes();
    let read = context_of(&payload);

    assert_eq!(PeriodicalTrigger::CLASS, read.trigger.class());
    assert_eq!(serialized, serialize(&Value::new_object(read)));
}

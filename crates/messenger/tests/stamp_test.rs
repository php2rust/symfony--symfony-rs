//! Upstream: symfony/messenger Tests/Stamp/HandledStampTest.php Tests/Stamp/DelayStampTest.php Tests/Stamp/RedeliveryStampTest.php Tests/Stamp/TransportNamesStampTest.php Tests/Stamp/SentToFailureTransportStampTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::stamp::{
    DelayStamp, HandledStamp, RedeliveryStamp, SentToFailureTransportStamp, TransportNamesStamp,
};
use symfony_clock::php::DateTimeImmutable;
use symfony_clock::test::ClockSensitiveTrait;

const DUMMY_COMMAND_HANDLER: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandHandler";

// HandledStampTest

#[test]
fn testConstruct() {
    let stamp = HandledStamp::new(Value::from("some result"), "FooHandler::__invoke()");
    assert_eq!(&Value::from("some result"), stamp.get_result());
    assert_eq!("FooHandler::__invoke()", stamp.get_handler_name());

    let stamp = HandledStamp::new(Value::from("some result"), "FooHandler::__invoke()");
    assert_eq!(&Value::from("some result"), stamp.get_result());
    assert_eq!("FooHandler::__invoke()", stamp.get_handler_name());
}

#[test]
fn testFromDescriptor() {
    let descriptor = HandlerDescriptor::new(
        format!("{DUMMY_COMMAND_HANDLER}::__invoke"),
        Arc::new(|_: &[Value]| Ok(Value::Null)),
        PhpArray::new(),
    );
    let stamp = HandledStamp::from_descriptor(&descriptor, Value::from("some_result"));
    assert_eq!(
        format!("{DUMMY_COMMAND_HANDLER}::__invoke"),
        stamp.get_handler_name()
    );
    assert_eq!(
        &Value::from("some_result"),
        stamp.get_result(),
        "result is forwarded to construct"
    );
}

// DelayStampTest

/// An interval of seconds and microseconds, as
/// `DateInterval::createFromDateString()` or `$interval->s`/`->f` set it.
fn interval(s: i64, microsecond: i64, invert: bool) -> DateInterval {
    DateInterval {
        y: 0,
        m: 0,
        d: 0,
        h: 0,
        i: 0,
        s,
        microsecond,
        invert,
    }
}

#[test]
fn testDelayFor() {
    let _clock = ClockSensitiveTrait::before_test();
    assert_eq!(
        30000,
        DelayStamp::delay_for(&interval(30, 0, false))
            .unwrap()
            .get_delay()
    );
    let minutes = DateInterval {
        i: 30,
        ..interval(0, 0, false)
    };
    assert_eq!(
        1_800_000,
        DelayStamp::delay_for(&minutes).unwrap().get_delay()
    );
    let hours = DateInterval {
        h: 30,
        ..interval(0, 0, false)
    };
    assert_eq!(
        108_000_000,
        DelayStamp::delay_for(&hours).unwrap().get_delay()
    );
    assert_eq!(
        -5000,
        DelayStamp::delay_for(&interval(-5, 0, false))
            .unwrap()
            .get_delay()
    );
}

#[test]
fn testDelayForWithFractionalSeconds() {
    let _clock = ClockSensitiveTrait::before_test();
    assert_eq!(
        250,
        DelayStamp::delay_for(&interval(0, 250_000, false))
            .unwrap()
            .get_delay()
    );
    assert_eq!(
        1250,
        DelayStamp::delay_for(&interval(1, 250_000, false))
            .unwrap()
            .get_delay()
    );
    assert_eq!(
        -1250,
        DelayStamp::delay_for(&interval(1, 250_000, true))
            .unwrap()
            .get_delay()
    );
}

#[test]
fn testDelayForRoundsToMilliseconds() {
    let _clock = ClockSensitiveTrait::before_test();
    assert_eq!(
        0,
        DelayStamp::delay_for(&interval(0, 400, false))
            .unwrap()
            .get_delay()
    );
    assert_eq!(
        1,
        DelayStamp::delay_for(&interval(0, 500, false))
            .unwrap()
            .get_delay()
    );
    assert_eq!(
        -1,
        DelayStamp::delay_for(&interval(0, 500, true))
            .unwrap()
            .get_delay()
    );
}

#[test]
fn testDelayUntil() {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("@1700000000").unwrap();
    let at = |s: &str| DateTimeImmutable::new(s, None).unwrap();
    assert_eq!(
        30000,
        DelayStamp::delay_until(&at("@1700000030")).get_delay()
    );
    assert_eq!(
        -5000,
        DelayStamp::delay_until(&at("@1699999995")).get_delay()
    );
}

#[test]
fn testDelayUntilWithFractionalSeconds() {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("@1700000000.25").unwrap();
    let at = |s: &str| DateTimeImmutable::new(s, None).unwrap();
    assert_eq!(
        29750,
        DelayStamp::delay_until(&at("@1700000030")).get_delay()
    );
    assert_eq!(
        30250,
        DelayStamp::delay_until(&at("@1700000030.5")).get_delay()
    );
    assert_eq!(
        -5250,
        DelayStamp::delay_until(&at("@1699999995")).get_delay()
    );
}

// RedeliveryStampTest

#[test]
fn testGetters() {
    let stamp = RedeliveryStamp::new(10, None);
    assert_eq!(10, stamp.get_retry_count());
    // getRedeliveredAt() is a DateTimeImmutable by its type.
    let _: &DateTimeImmutable = stamp.get_redelivered_at();
}

#[test]
fn testSerialization() {
    let date =
        DateTimeImmutable::create_from_format("Y-m-d\\TH:i:sO", "2005-08-15T15:52:01+0000", None)
            .unwrap();
    let stamp = RedeliveryStamp::new(10, Some(date));
    assert_eq!(
        "2005-08-15T15:52:01+0000",
        stamp.get_redelivered_at().format("Y-m-d\\TH:i:sO")
    );
}

#[test]
fn testRedeliveryAt() {
    let redelivered_at = DateTimeImmutable::new("+2minutes", None).unwrap();
    let stamp = RedeliveryStamp::new(10, Some(redelivered_at.clone()));
    assert_eq!(&redelivered_at, stamp.get_redelivered_at());
}

// TransportNamesStampTest

#[test]
fn testGetSenders() {
    let configured_senders = ["first_transport", "second_transport", "other_transport"];
    let stamp = TransportNamesStamp::new(configured_senders);
    let stamp_senders = stamp.get_transport_names();
    assert_eq!(configured_senders.len(), stamp_senders.len());
    for (key, sender) in configured_senders.iter().enumerate() {
        assert_eq!(sender, &stamp_senders[key]);
    }
}

#[test]
fn testGetIndividualSender() {
    let stamp = TransportNamesStamp::new(["first_transport"]);
    let stamp_senders = stamp.get_transport_names();
    assert_eq!(1, stamp_senders.len());
    assert_eq!("first_transport", stamp_senders[0]);
}

// SentToFailureTransportStampTest

#[test]
fn testGetOriginalReceiverName() {
    let stamp = SentToFailureTransportStamp::new("original_receiver");
    assert_eq!("original_receiver", stamp.get_original_receiver_name());
}

// ValidationStampTest: tests/validation_middleware_test.rs

#[test]
fn testDeserialization() {
    use php2rs_rustfony_messenger::Envelope;
    use php2rs_rustfony_messenger::stamp::Stamp;
    use php2rs_rustfony_messenger::transport::serialization::{Serializer, SerializerInterface};
    use symfony_serializer::encoder::JsonEncoder;
    use symfony_serializer::normalizer::{
        ArrayDenormalizer, ObjectNormalizer, ObjectNormalizerArgs,
    };

    let stamp = TransportNamesStamp::new(["foo"]);
    let symfony = symfony_serializer::Serializer::new(
        vec![
            Arc::new(ArrayDenormalizer::new()),
            Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
        ],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap();
    let serializer = Serializer::new(Some(symfony), "json", PhpArray::new(), Vec::new()).unwrap();

    let envelope = Envelope::new(
        crate::support::std_class(),
        vec![Arc::new(stamp.clone()) as Stamp],
    );
    let deserialized = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();

    let deserialized_stamp = deserialized
        .last_of::<TransportNamesStamp>(TransportNamesStamp::CLASS)
        .expect("a TransportNamesStamp");
    assert_eq!(stamp, deserialized_stamp);
}

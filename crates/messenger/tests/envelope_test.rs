//! Upstream: symfony/messenger Tests/EnvelopeTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{DelayStamp, ReceivedStamp, Stamp, ValidationStamp, stamp};

use crate::support::{DummyStamp, dummy_message, envelopes_equal, same_stamp, std_class};

const NON_EXISTENT_STAMP: &str = "Symfony\\Component\\Messenger\\Tests\\NonExistentStamp";
const FOO_BAR_INTERFACE: &str = "Symfony\\Component\\Messenger\\Tests\\DummyFooBarStampInterface";
const NOTHING_IMPLEMENTS_ME: &str =
    "Symfony\\Component\\Messenger\\Tests\\DummyNothingImplementsMeStampInterface";
const IMPLEMENTS_FOO_BAR: &str = "Symfony\\Component\\Messenger\\Tests\\DummyImplementsFooBarStamp";
const EXTENDS_FOO_BAR: &str = "Symfony\\Component\\Messenger\\Tests\\DummyExtendsFooBarStamp";

#[test]
fn testConstruct() {
    let received_stamp = stamp(ReceivedStamp::new("transport"));
    let dummy = dummy_message("dummy");
    let envelope = Envelope::new(Arc::clone(&dummy), vec![Arc::clone(&received_stamp)]);
    assert!(Arc::ptr_eq(&dummy, envelope.get_message()));
    let stamps = envelope.all();
    let (_, received) = stamps
        .iter()
        .find(|(class, _)| class == ReceivedStamp::CLASS)
        .unwrap();
    assert!(same_stamp(&received_stamp, &received[0]));
}

#[test]
fn testWithReturnsNewInstance() {
    // Envelopes are values: `with()` gives another one and leaves this
    // one unchanged.
    let envelope = Envelope::new(dummy_message("dummy"), vec![]);
    let with = envelope.with_stamp(ReceivedStamp::new("transport"));
    assert!(envelope.all().is_empty());
    assert_eq!(1, with.all().len());
}

#[test]
fn testWithoutAll() {
    let envelope = Envelope::new(
        dummy_message("dummy"),
        vec![
            stamp(ReceivedStamp::new("transport1")),
            stamp(ReceivedStamp::new("transport2")),
            stamp(DelayStamp::new(5000)),
        ],
    );
    let envelope = envelope.without_all(ReceivedStamp::CLASS);
    assert!(envelope.all_of(ReceivedStamp::CLASS).is_empty());
    assert_eq!(1, envelope.all_of(DelayStamp::CLASS).len());
}

#[test]
fn testWithoutAllWithNonExistentStampClass() {
    let envelope = Envelope::new(dummy_message("dummy"), vec![]);
    assert!(envelope.without_all(NON_EXISTENT_STAMP).all().is_empty());
}

#[test]
fn testWithoutStampsOfType() {
    let implements: Stamp = Arc::new(DummyStamp {
        class: IMPLEMENTS_FOO_BAR,
        parents: &[FOO_BAR_INTERFACE],
    });
    let extends: Stamp = Arc::new(DummyStamp {
        class: EXTENDS_FOO_BAR,
        parents: &[IMPLEMENTS_FOO_BAR, FOO_BAR_INTERFACE],
    });
    let envelope = Envelope::new(
        dummy_message("dummy"),
        vec![stamp(ReceivedStamp::new("transport1")), extends, implements],
    );

    let envelope2 = envelope.without_stamps_of_type(NOTHING_IMPLEMENTS_ME);
    assert!(envelopes_equal(&envelope, &envelope2));

    let envelope3 = envelope2.without_stamps_of_type(ReceivedStamp::CLASS);
    assert!(envelope3.all_of(ReceivedStamp::CLASS).is_empty());

    let envelope4 = envelope3.without_stamps_of_type(IMPLEMENTS_FOO_BAR);
    assert!(envelope4.all_of(IMPLEMENTS_FOO_BAR).is_empty());
    assert!(envelope4.all_of(EXTENDS_FOO_BAR).is_empty());

    let envelope5 = envelope3.without_stamps_of_type(FOO_BAR_INTERFACE);
    assert!(envelope5.all().is_empty());
}

#[test]
fn testWithoutStampsOfTypeWithNonExistentStampClass() {
    let envelope = Envelope::new(dummy_message("dummy"), vec![]);
    assert!(
        envelope
            .without_stamps_of_type(NON_EXISTENT_STAMP)
            .all()
            .is_empty()
    );
}

#[test]
fn testLast() {
    let received_stamp = stamp(ReceivedStamp::new("transport"));
    let envelope = Envelope::new(dummy_message("dummy"), vec![Arc::clone(&received_stamp)]);
    assert!(same_stamp(
        &received_stamp,
        &envelope.last(ReceivedStamp::CLASS).unwrap()
    ));
    assert!(envelope.last(ValidationStamp::CLASS).is_none());
}

#[test]
fn testLastWithNonExistentStampClass() {
    let envelope = Envelope::new(dummy_message("dummy"), vec![]);
    assert!(envelope.last(NON_EXISTENT_STAMP).is_none());
}

#[test]
fn testAll() {
    let received_stamp = stamp(ReceivedStamp::new("transport"));
    let validation_stamp = stamp(ValidationStamp::new(Value::Array(PhpArray::list([
        Value::from("foo"),
    ]))));
    let envelope = Envelope::new(dummy_message("dummy"), vec![])
        .with([Arc::clone(&received_stamp)])
        .with([Arc::clone(&validation_stamp)]);
    let stamps = envelope.all();
    let of = |class: &str| {
        stamps
            .iter()
            .find(|(c, _)| c == class)
            .map(|(_, s)| s[0].clone())
            .unwrap()
    };
    assert!(same_stamp(&received_stamp, &of(ReceivedStamp::CLASS)));
    assert!(same_stamp(&validation_stamp, &of(ValidationStamp::CLASS)));
}

#[test]
fn testAllWithNonExistentStampClass() {
    let envelope = Envelope::new(dummy_message("dummy"), vec![]);
    assert!(envelope.all_of(NON_EXISTENT_STAMP).is_empty());
}

#[test]
fn testWrapWithMessage() {
    let message = std_class();
    let received = stamp(ReceivedStamp::new("transport"));
    let envelope = Envelope::wrap(Arc::clone(&message), vec![Arc::clone(&received)]);
    assert!(Arc::ptr_eq(&message, envelope.get_message()));
    assert_eq!(1, envelope.all().len());
    assert_eq!(ReceivedStamp::CLASS, envelope.all()[0].0);
    assert_eq!(1, envelope.all()[0].1.len());
    assert!(same_stamp(&received, &envelope.all()[0].1[0]));
}

#[test]
fn testWrapWithEnvelope() {
    let envelope = Envelope::new(std_class(), vec![stamp(DelayStamp::new(5))]);
    let envelope = Envelope::wrap(
        envelope.into_object(),
        vec![stamp(ReceivedStamp::new("transport"))],
    );
    assert_eq!(1, envelope.all_of(DelayStamp::CLASS).len());
    assert_eq!(1, envelope.all_of(ReceivedStamp::CLASS).len());
}

//! Upstream: symfony/messenger Tests/EnvelopeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::stamp::{DelayStamp, ReceivedStamp, Stamp, ValidationStamp, stamp};
use php2rs_rustfony_messenger::transport::serialization::classes;

use crate::php_serializer_test::{
    list, load_fixtures, object, replace, serialize_envelope, serialized, stamps,
};
use crate::support::{
    DUMMY_MESSAGE, DummyStamp, dummy_message, envelopes_equal, same_stamp, std_class,
};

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

/// `unserialize($serialized)` of an envelope: the envelope, or what
/// `__wakeup()` threw.
fn unserialize_envelope(serialized: &[u8]) -> Result<Envelope, Thrown> {
    match classes::unserialize(serialized)? {
        Some(Value::Object(object)) => Ok(object
            .downcast_ref::<Envelope>()
            .expect("an envelope")
            .clone()),
        other => panic!("not an envelope: {other:?}"),
    }
}

#[test]
fn testUnserializeKeepsWellFormedEnvelopes() {
    load_fixtures();
    let envelope = Envelope::new(dummy_message("dummy"), vec![]);

    assert!(envelopes_equal(
        &envelope,
        &unserialize_envelope(&serialized(envelope.clone())).unwrap()
    ));

    let envelope = Envelope::new(
        dummy_message("dummy"),
        vec![
            stamp(ReceivedStamp::new("a")),
            stamp(DelayStamp::new(5)),
            stamp(ReceivedStamp::new("b")),
        ],
    );
    let unserialized = unserialize_envelope(&serialized(envelope.clone())).unwrap();

    assert!(envelopes_equal(&envelope, &unserialized));
    let classes: Vec<&str> = unserialized.all().iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(vec![ReceivedStamp::CLASS, DelayStamp::CLASS], classes);
}

#[test]
fn testUnserializeKeepsStampsOfMissingClasses() {
    load_fixtures();
    let serialized = serialized(Envelope::new(
        dummy_message("dummy"),
        vec![stamp(DelayStamp::new(5))],
    ));
    // simulate a stamp class that was removed from the code base
    let serialized = replace(&serialized, b"DelayStamp", b"DelayStomp");

    let envelope = unserialize_envelope(&serialized).unwrap();

    assert_eq!(
        "__PHP_Incomplete_Class",
        envelope.all_of("Symfony\\Component\\Messenger\\Stamp\\DelayStomp")[0].class()
    );
}

#[test]
fn testUnserializeRejectsStampsFiledUnderAnotherClass() {
    load_fixtures();
    let delayed = serialized(Envelope::new(
        dummy_message("dummy"),
        vec![stamp(DelayStamp::new(5))],
    ));
    let missing_stamp = classes::unserialize(b"O:12:\"MissingStamp\":0:{}")
        .unwrap()
        .unwrap();
    let incomplete = serialize_envelope(&[
        (
            "stamps",
            stamps(vec![("__PHP_Incomplete_Class", list(vec![missing_stamp]))]),
        ),
        ("message", object(dummy_message("dummy"))),
    ]);
    let serialized_name = |name: &str| serialize(&Value::from(name)).as_bytes().to_vec();

    for serialized in [
        replace(
            &delayed,
            &serialized_name(DelayStamp::CLASS),
            &serialized_name(ReceivedStamp::CLASS),
        ),
        replace(
            &incomplete,
            &serialized_name("__PHP_Incomplete_Class"),
            &serialized_name(DelayStamp::CLASS),
        ),
    ] {
        let Err(e) = unserialize_envelope(&serialized) else {
            panic!("Unserializing an envelope that files a stamp under another class should fail.");
        };
        assert_eq!("BadMethodCallException", e.class);
        assert_eq!(
            format!("Cannot unserialize {}", Envelope::CLASS),
            e.message.to_string_lossy()
        );
    }
}

#[test]
fn testUnserializeRejectsObjectsThatAreNotStamps() {
    load_fixtures();
    // `new Envelope(new DummyMessage('dummy'), [new DummyMessage('not a stamp')])`
    let serialized = serialize_envelope(&[
        (
            "stamps",
            stamps(vec![(
                DUMMY_MESSAGE,
                list(vec![object(dummy_message("not a stamp"))]),
            )]),
        ),
        ("message", object(dummy_message("dummy"))),
    ]);

    let e = unserialize_envelope(&serialized).unwrap_err();

    assert_eq!("BadMethodCallException", e.class);
    assert_eq!(
        format!("Cannot unserialize {}", Envelope::CLASS),
        e.message.to_string_lossy()
    );
}

/// Upstream also asserts that the two envelopes hold one `DelayStamp`
/// object: a stamp here is a value, rebuilt for each envelope.
#[test]
fn testUnserializeKeepsEnvelopesThatShareObjects() {
    load_fixtures();
    let delay = stamp(DelayStamp::new(5));
    let message = dummy_message("dummy");
    let envelope = Envelope::new(Arc::clone(&message), vec![Arc::clone(&delay)])
        .with([stamp(ReceivedStamp::new("a"))]);
    let envelopes = [
        envelope.clone(),
        envelope.clone(),
        envelope.with([stamp(ReceivedStamp::new("b"))]),
        Envelope::new(message, vec![delay]),
    ];
    let serialized = serialize(&Value::Array(PhpArray::list(
        envelopes
            .iter()
            .map(|envelope| Value::Object(envelope.clone().into_object())),
    )));

    let Value::Array(unserialized) = classes::unserialize(serialized.as_bytes())
        .unwrap()
        .unwrap()
    else {
        panic!("not an array");
    };
    let unserialized: Vec<Envelope> = unserialized
        .iter()
        .map(|(_, value)| {
            let object = value.as_object().unwrap();
            object.downcast_ref::<Envelope>().unwrap().clone()
        })
        .collect();

    assert_eq!(envelopes.len(), unserialized.len());
    for (expected, actual) in envelopes.iter().zip(&unserialized) {
        assert!(envelopes_equal(expected, actual));
    }
    assert!(Arc::ptr_eq(
        unserialized[0].get_message(),
        unserialized[3].get_message()
    ));
}

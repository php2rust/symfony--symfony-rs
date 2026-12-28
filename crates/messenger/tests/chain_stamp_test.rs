//! Upstream: symfony/messenger Tests/Stamp/ChainStampTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::ExceptionClass;
use php2rs_rustfony_messenger::stamp::{ChainStamp, DelayStamp, ReceivedStamp, Stamp};

use crate::support::{
    assert_unserializable, dummy_message, enveloped, same_stamp, second_message, std_class,
};

fn delay() -> Stamp {
    Arc::new(DelayStamp::new(1000))
}

/// `$message->getMessage()` and `$message->all(DelayStamp::class)` of a
/// chained envelope.
fn envelope_of(message: &Object) -> &Envelope {
    message.downcast_ref::<Envelope>().expect("an envelope")
}

fn assert_same_messages(expected: &[&Object], stamp: &ChainStamp) {
    let messages = stamp.get_messages();
    assert_eq!(expected.len(), messages.len());
    for (expected, actual) in expected.iter().zip(messages) {
        assert!(Arc::ptr_eq(expected, actual));
    }
}

fn assert_same_stamps(expected: &[&Stamp], actual: &[Stamp]) {
    assert_eq!(expected.len(), actual.len());
    for (expected, actual) in expected.iter().zip(actual) {
        assert!(same_stamp(expected, actual));
    }
}

#[test]
fn testMessagesAreKeptInOrder() {
    let first = dummy_message("first");
    let second = second_message();

    let stamp = ChainStamp::new([Arc::clone(&first), Arc::clone(&second)]).unwrap();

    assert_same_messages(&[&first, &second], &stamp);
}

#[test]
fn testEnvelopesAreAccepted() {
    let message = dummy_message("first");
    let delay = delay();
    let envelope = enveloped(Arc::clone(&message), vec![Arc::clone(&delay)]);

    let stamp = ChainStamp::new([envelope, second_message()]).unwrap();

    let first = envelope_of(&stamp.get_messages()[0]);
    assert!(Arc::ptr_eq(&message, first.get_message()));
    assert_same_stamps(&[&delay], first.all_of(DelayStamp::CLASS));
}

#[test]
fn testTheStampsAnEnvelopeCannotCarryToATransportAreDropped() {
    let delay = delay();
    let received = Arc::new(ReceivedStamp::new("async"));
    let envelope = enveloped(second_message(), vec![Arc::clone(&delay), received]);

    let stamp = ChainStamp::new([envelope]).unwrap();

    let first = envelope_of(&stamp.get_messages()[0]);
    assert_same_stamps(&[], first.all_of(ReceivedStamp::CLASS));
    assert_same_stamps(&[&delay], first.all_of(DelayStamp::CLASS));
}

#[test]
fn testEmptyChainIsRejected() {
    let error = ChainStamp::new([]).unwrap_err();

    assert_eq!(ExceptionClass::InvalidArgument.fqcn(), error.class());
    assert_eq!(
        "A chain needs at least one message.",
        error.message().to_string_lossy()
    );
}

#[test]
fn testEnvelopeCarriesTheNextMessagesInAChain() {
    let first = dummy_message("first");
    let second = second_message();
    let third = dummy_message("third");
    let delay = delay();

    let envelope = ChainStamp::envelope(
        Arc::clone(&first),
        [
            Arc::clone(&second),
            enveloped(Arc::clone(&third), vec![Arc::clone(&delay)]),
        ],
    );

    assert!(Arc::ptr_eq(&first, envelope.get_message()));
    assert_eq!(1, envelope.all_of(ChainStamp::CLASS).len());
    let chain = envelope.last_of::<ChainStamp>(ChainStamp::CLASS).unwrap();
    let [next, last] = chain.get_messages() else {
        panic!("two messages expected");
    };
    assert!(Arc::ptr_eq(&second, next));
    assert!(Arc::ptr_eq(&third, envelope_of(last).get_message()));
    assert_same_stamps(&[&delay], envelope_of(last).all_of(DelayStamp::CLASS));
}

#[test]
fn testEnvelopeKeepsTheStampsOfTheFirstEnvelope() {
    let message = dummy_message("first");
    let second = second_message();
    let third = dummy_message("third");
    let delay = delay();
    let chain = Arc::new(ChainStamp::new([Arc::clone(&second)]).unwrap());
    let first = enveloped(Arc::clone(&message), vec![Arc::clone(&delay), chain]);

    let envelope = ChainStamp::envelope(first, [Arc::clone(&third)]);

    assert!(Arc::ptr_eq(&message, envelope.get_message()));
    assert_same_stamps(&[&delay], envelope.all_of(DelayStamp::CLASS));
    let chains: Vec<&ChainStamp> = envelope
        .all_of(ChainStamp::CLASS)
        .iter()
        .map(|stamp| {
            (&**stamp as &dyn php2rs_compatibility_tools::value::PhpObject)
                .downcast_ref()
                .unwrap()
        })
        .collect();
    assert_eq!(2, chains.len());
    assert_same_messages(&[&second], chains[0]);
    assert_same_messages(&[&third], chains[1]);
}

#[test]
fn testEnvelopeOfASingleMessageHasNoChain() {
    let first = std_class();

    let envelope = ChainStamp::envelope(Arc::clone(&first), []);

    assert!(Arc::ptr_eq(&first, envelope.get_message()));
    assert_eq!(0, envelope.all().len());
}

#[test]
fn testSerializable() {
    let second = enveloped(second_message(), vec![delay()]);

    assert_unserializable(ChainStamp::new([dummy_message("first"), second]).unwrap());
}

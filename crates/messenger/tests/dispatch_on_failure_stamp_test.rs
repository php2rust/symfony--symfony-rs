//! Upstream: symfony/messenger Tests/Stamp/DispatchOnFailureStampTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::stamp::{
    DelayStamp, DispatchOnFailureStamp, HandlerArgumentsStamp, ReceivedStamp, Stamp, TrustStamp,
};

use crate::support::{assert_unserializable, dummy_message, enveloped, same_envelope};

fn delay() -> Stamp {
    Arc::new(DelayStamp::new(1000))
}

/// The envelope of `$stamp->getMessage()`.
fn envelope_of(stamp: &DispatchOnFailureStamp) -> &Envelope {
    stamp.get_message().downcast_ref().expect("an envelope")
}

#[test]
fn testMessageIsKept() {
    let message = dummy_message("failed");

    let stamp = DispatchOnFailureStamp::new(Arc::clone(&message));

    assert!(Arc::ptr_eq(&message, stamp.get_message()));
}

#[test]
fn testEnvelopeIsAccepted() {
    let envelope = Envelope::new(dummy_message("failed"), vec![delay()]);

    let stamp = DispatchOnFailureStamp::new(envelope.clone().into_object());

    assert!(same_envelope(&envelope, envelope_of(&stamp)));
}

#[test]
fn testTheNonSendableStampsOfAnEnvelopeAreDropped() {
    let message = dummy_message("failure");
    let delay_stamp = delay();

    let stamp = DispatchOnFailureStamp::new(enveloped(
        Arc::clone(&message),
        vec![
            Arc::clone(&delay_stamp),
            Arc::new(ReceivedStamp::new("async")),
            Arc::new(HandlerArgumentsStamp::new(php_array!["local"])),
            Arc::new(TrustStamp::trusted()),
        ],
    ));

    let expected = Envelope::new(message, vec![delay_stamp]);
    assert!(same_envelope(&expected, envelope_of(&stamp)));
}

#[test]
fn testSerializable() {
    let envelope = enveloped(dummy_message("failed"), vec![delay()]);

    assert_unserializable(DispatchOnFailureStamp::new(envelope));
}

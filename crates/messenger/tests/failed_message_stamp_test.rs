//! Upstream: symfony/messenger Tests/Stamp/FailedMessageStampTest.php

use std::sync::Arc;

use php2rs_rustfony_messenger::stamp::{DelayStamp, FailedMessageStamp};

use crate::support::{assert_unserializable, dummy_message, enveloped};

#[test]
fn testMessageIsKept() {
    let message = dummy_message("failed");

    let stamp = FailedMessageStamp::new(Arc::clone(&message));

    assert!(Arc::ptr_eq(&message, stamp.get_message()));
}

#[test]
fn testOnlyTheMessageOfAnEnvelopeIsKept() {
    let message = dummy_message("failed");
    let envelope = enveloped(Arc::clone(&message), vec![Arc::new(DelayStamp::new(1000))]);

    let stamp = FailedMessageStamp::new(envelope);

    assert!(Arc::ptr_eq(&message, stamp.get_message()));
}

#[test]
fn testSerializable() {
    assert_unserializable(FailedMessageStamp::new(dummy_message("failed")));
}

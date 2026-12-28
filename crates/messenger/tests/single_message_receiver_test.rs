//! Upstream: symfony/messenger Tests/Transport/Receiver/SingleMessageReceiverTest.php

use std::sync::Arc;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::transport::receiver::{ReceiverInterface, SingleMessageReceiver};

use crate::support::{MockReceiver, same_envelope, std_class};

#[test]
fn testItReceivesOnlyOneMessage() {
    let inner_receiver = Arc::new(MockReceiver::default());
    let envelope = Envelope::new(std_class(), Vec::new());

    let receiver = SingleMessageReceiver::new(inner_receiver, envelope.clone());
    let envelopes = receiver.get(None).unwrap();
    assert_eq!(1, envelopes.len());
    assert!(same_envelope(&envelopes[0], &envelope));

    assert!(receiver.get(None).unwrap().is_empty());
}

#[test]
fn testCallsAreForwarded() {
    let envelope = Envelope::new(std_class(), Vec::new());

    let inner_receiver = Arc::new(MockReceiver::default());

    let receiver = SingleMessageReceiver::new(inner_receiver.clone(), envelope.clone());
    receiver.ack(&envelope).unwrap();
    receiver.reject(&envelope).unwrap();

    let acked = inner_receiver.acked.lock().unwrap();
    let rejected = inner_receiver.rejected.lock().unwrap();
    assert_eq!(1, acked.len());
    assert!(same_envelope(&envelope, &acked[0]));
    assert_eq!(1, rejected.len());
    assert!(same_envelope(&envelope, &rejected[0]));
}

//! Upstream: symfony/messenger Tests/Transport/Receiver/SingleMessageReceiverTest.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::Result;
use php2rs_rustfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ReceiverInterface, SingleMessageReceiver,
};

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

/// `createMock(KeepaliveReceiverInterface::class)`.
#[derive(Default)]
struct KeepaliveReceiver {
    receiver: MockReceiver,
    keepalives: Mutex<Vec<(Envelope, Option<i64>)>>,
}

impl ReceiverInterface for KeepaliveReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.receiver.get(fetch_size)
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.receiver.ack(envelope)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.receiver.reject(envelope)
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for KeepaliveReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.keepalives
            .lock()
            .unwrap()
            .push((envelope.clone(), seconds));
        Ok(())
    }
}

#[test]
fn testKeepaliveIsForwarded() {
    let envelope = Envelope::new(std_class(), Vec::new());

    let inner_receiver = Arc::new(KeepaliveReceiver::default());

    let receiver = SingleMessageReceiver::new(inner_receiver.clone(), envelope.clone());
    let receiver = receiver.as_keepalive_receiver().unwrap();
    receiver.keepalive(&envelope, Some(5)).unwrap();

    let keepalives = inner_receiver.keepalives.lock().unwrap();
    assert_eq!(1, keepalives.len());
    assert!(same_envelope(&envelope, &keepalives[0].0));
    assert_eq!(Some(5), keepalives[0].1);
}

#[test]
fn testKeepaliveIsIgnoredWhenTheReceiverDoesNotSupportIt() {
    let envelope = Envelope::new(std_class(), Vec::new());

    let inner_receiver = Arc::new(MockReceiver::default());

    SingleMessageReceiver::new(inner_receiver.clone(), envelope.clone())
        .keepalive(&envelope, Some(5))
        .unwrap();

    assert!(inner_receiver.acked.lock().unwrap().is_empty());
    assert!(inner_receiver.rejected.lock().unwrap().is_empty());
}

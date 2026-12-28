//! Upstream: symfony/notifier Tests/TexterTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::Chatter;
use php2rs_rustfony_notifier::message::same;
use php2rs_rustfony_notifier::transport::TransportInterface;

use crate::support::{DummyMessage, MockBus, MockTransport, Send};

#[test]
fn testSendWithoutBus() {
    let message = DummyMessage::shared();
    let transport = MockTransport::new("any", true, vec![Send::Sent("any")]);

    let texter = Chatter::texter(transport.shared(), None, None);
    let sent = texter
        .send(&message)
        .expect("sent")
        .expect("a sent message");

    assert_eq!(1, transport.send_calls());
    assert_eq!("any", sent.get_transport());
    assert!(same(&message, sent.get_original_message()));
}

#[test]
fn testSendWithBus() {
    let message = DummyMessage::shared();
    let transport = MockTransport::new("any", true, vec![]);
    let bus = Arc::new(MockBus::default());

    let texter = Chatter::texter(transport.shared(), Some(bus.clone()), None);
    assert!(texter.send(&message).expect("dispatched").is_none());

    assert_eq!(0, transport.send_calls());
    let messages = bus.messages.lock().expect("lock");
    assert_eq!(1, messages.len());
    assert!(same(&message, &messages[0]));
}

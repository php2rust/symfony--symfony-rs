//! Upstream: symfony/notifier Tests/Transport/NullTransportTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::transport::{NullTransport, TransportInterface};

use crate::support::{DummyMessage, MockDispatcher};

#[test]
fn testToString() {
    assert_eq!("null", NullTransport::new(None).to_string());
}

#[test]
fn testSend() {
    let dispatcher = Arc::new(MockDispatcher::default());
    let null_transport = NullTransport::new(Some(dispatcher.clone()));

    null_transport.send(&DummyMessage::shared()).expect("sent");

    assert_eq!(2, dispatcher.events.lock().expect("lock").len());
}

//! Upstream: symfony/notifier Tests/Message/NullMessageTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::message::{MessageInterface, NullMessage, SharedMessage};
use rstest::rstest;

use crate::support::DummyMessage;

#[rstest]
#[case::without_transport(DummyMessage::without_transport())]
#[case::with_transport(DummyMessage::with_transport())]
fn testCanBeConstructed(#[case] message: SharedMessage) {
    let null_message = NullMessage::new(message.clone());

    assert_eq!(message.subject(), null_message.subject());
    assert_eq!(message.recipient_id(), null_message.recipient_id());
    assert_eq!(
        message.options().map(|o| Arc::as_ptr(&o).cast::<()>()),
        null_message.options().map(|o| Arc::as_ptr(&o).cast::<()>())
    );
    assert_eq!(message.transport(), null_message.transport());
}

//! Upstream: symfony/notifier Tests/Transport/TransportsTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::message::{ChatMessage, SharedMessage, same};
use php2rs_rustfony_notifier::transport::{TransportInterface, Transports};

use crate::support::{MockTransport, Send};

#[test]
fn testSendToTransportDefinedByMessage() {
    let one = MockTransport::new("one", true, vec![Send::Sent("one")]);
    let transports = Transports::new([("one".to_owned(), one.shared())]);
    let message: SharedMessage = Arc::new(ChatMessage::new("subject", None));

    let sent_message = transports
        .send(&message)
        .expect("sent")
        .expect("a sent message");

    assert_eq!(1, one.send_calls());
    assert!(same(&message, sent_message.get_original_message()));
    assert_eq!("one", sent_message.get_transport());
}

#[test]
fn testSendToFirstSupportedTransportIfMessageDoesNotDefineATransport() {
    let one = MockTransport::new("one", false, vec![]);
    let two = MockTransport::new("two", true, vec![Send::Sent("two")]);
    let transports = Transports::new([
        ("one".to_owned(), one.shared()),
        ("two".to_owned(), two.shared()),
    ]);
    let message: SharedMessage = Arc::new(ChatMessage::new("subject", None));

    let sent_message = transports
        .send(&message)
        .expect("sent")
        .expect("a sent message");

    assert_eq!((0, 1), (one.send_calls(), two.send_calls()));
    assert!(same(&message, sent_message.get_original_message()));
    assert_eq!("two", sent_message.get_transport());
}

#[test]
fn testThrowExceptionIfNoSupportedTransportWasFound() {
    let one = MockTransport::new("one", false, vec![]);
    let transports = Transports::new([("one".to_owned(), one.shared())]);
    let message: SharedMessage = Arc::new(ChatMessage::new("subject", None));

    let error = transports.send(&message).expect_err("LogicException");

    assert_eq!(1, one.supports_calls());
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert!(error.message().contains(
        "None of the available transports support the given message (available transports: \"one\""
    ));
}

#[test]
fn testThrowExceptionIfTransportDefinedByMessageIsNotSupported() {
    let one = MockTransport::new("one", false, vec![]);
    let two = MockTransport::new("two", true, vec![]);
    let transports = Transports::new([
        ("one".to_owned(), one.shared()),
        ("two".to_owned(), two.shared()),
    ]);
    let chat = ChatMessage::new("subject", None);
    chat.set_transport(Some("one"));
    let message: SharedMessage = Arc::new(chat);

    let error = transports.send(&message).expect_err("LogicException");

    assert_eq!((1, 0), (one.supports_calls(), two.supports_calls()));
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert!(
        error
            .message()
            .contains("The \"one\" transport does not support the given message.")
    );
}

#[test]
fn testThrowExceptionIfTransportDefinedByMessageDoesNotExist() {
    let one = MockTransport::new("one", true, vec![]);
    let transports = Transports::new([("one".to_owned(), one.shared())]);
    let chat = ChatMessage::new("subject", None);
    chat.set_transport(Some("two"));
    let message: SharedMessage = Arc::new(chat);

    let error = transports
        .send(&message)
        .expect_err("InvalidArgumentException");

    assert_eq!(0, one.supports_calls());
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(
        error
            .message()
            .contains("The \"two\" transport does not exist (available transports: \"one\").")
    );
}

//! Upstream: symfony/notifier Tests/Event/FailedMessageEventTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::Error;
use php2rs_rustfony_notifier::event::{FailedMessageEvent, MessageEvent};
use php2rs_rustfony_notifier::exception::Class;
use php2rs_rustfony_notifier::message::{
    ChatMessage, SentMessage, SharedMessage, SmsMessage, same,
};
use php2rs_rustfony_notifier::transport::AbstractTransport;
use rstest::rstest;

use crate::support::{DummyMessage, MockDispatcher};

fn chat() -> (SharedMessage, Error) {
    (
        Arc::new(ChatMessage::new("subject", None)),
        Error::new(Class::Other(vec!["RuntimeException".to_owned()]), ""),
    )
}

fn sms() -> (SharedMessage, Error) {
    (
        Arc::new(SmsMessage::new("+3312345678", "subject", "", None).expect("message")),
        Error::new(Class::Other(vec!["Exception".to_owned()]), ""),
    )
}

#[rstest]
#[case::chat(chat())]
#[case::sms(sms())]
fn testConstruct(#[case] (message, error): (SharedMessage, Error)) {
    let event = FailedMessageEvent::new(message.clone(), error.clone());
    assert_eq!(
        format!("{event:?}"),
        format!("{:?}", FailedMessageEvent::new(message, error))
    );
}

#[rstest]
#[case::chat(chat())]
#[case::sms(sms())]
fn testGetMessage(#[case] (message, error): (SharedMessage, Error)) {
    let event = FailedMessageEvent::new(message.clone(), error);
    assert!(same(&message, event.get_message()));
}

#[rstest]
#[case::chat(chat())]
#[case::sms(sms())]
fn testGetError(#[case] (message, error): (SharedMessage, Error)) {
    let event = FailedMessageEvent::new(message, error.clone());
    // `assertSame()`: the error is the one given (errors are values here).
    assert_eq!(format!("{error:?}"), format!("{:?}", event.get_error()));
}

#[test]
fn testFailedMessageEventIsDisptachIfError() {
    let dispatcher = Arc::new(MockDispatcher::default());
    let transport = AbstractTransport::new(Some(dispatcher.clone()));
    let exception = Error::new(
        Class::Other(vec![
            "Symfony\\Component\\Notifier\\Tests\\Event\\NullTransportException".to_owned(),
            "Exception".to_owned(),
            "Throwable".to_owned(),
        ]),
        "",
    );
    let message = DummyMessage::shared();

    let thrown = exception.clone();
    let result = transport.send(
        &message,
        move |_| -> php2rs_rustfony_notifier::Result<SentMessage> { Err(thrown) },
    );
    assert!(result.is_err());

    let events = dispatcher.events.lock().expect("lock");
    assert_eq!(
        vec![
            format!("{:?}", MessageEvent::new(message.clone(), false)),
            format!("{:?}", FailedMessageEvent::new(message.clone(), exception)),
        ],
        *events
    );
}

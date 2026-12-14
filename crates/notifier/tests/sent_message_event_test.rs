//! Upstream: symfony/notifier Tests/Event/SentMessageEventTest.php

use std::sync::Arc;

use php_value::PhpArray;
use rstest::rstest;
use symfony_notifier::event::SentMessageEvent;
use symfony_notifier::message::{ChatMessage, SentMessage, SmsMessage};

fn chat() -> SentMessage {
    SentMessage::new(
        Arc::new(ChatMessage::new("subject", None)),
        "null_transport",
        PhpArray::new(),
    )
}

fn sms() -> SentMessage {
    SentMessage::new(
        Arc::new(SmsMessage::new("+3312345678", "subject", "", None).expect("message")),
        "null_transport",
        PhpArray::new(),
    )
}

#[rstest]
#[case::chat(chat())]
#[case::sms(sms())]
fn testConstruct(#[case] message: SentMessage) {
    let event = SentMessageEvent::new(message.clone());
    assert_eq!(
        format!("{event:?}"),
        format!("{:?}", SentMessageEvent::new(message))
    );
}

#[rstest]
#[case::chat(chat())]
#[case::sms(sms())]
fn testGetMessage(#[case] message: SentMessage) {
    let event = SentMessageEvent::new(message.clone());
    assert!(message.same(event.get_message()));
}

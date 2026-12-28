//! Upstream: symfony/mailer Tests/DataCollector/MessageDataCollectorTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::data_collector::MessageDataCollector;
use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::MessageLoggerListener;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::DataCollectorInterface;
use symfony_mime::header::HeaderBody;

use crate::support::{email, envelope};

fn create_message_event(subject: &str) -> MessageEvent {
    let mut message = email("fabien@example.com", "helene@example.com", "Body");
    message.subject(subject).expect("subject");
    MessageEvent::new(
        SharedMessage::new(message),
        envelope("fabien@example.com", "helene@example.com"),
        "smtp",
        false,
    )
}

fn collect(collector: &mut MessageDataCollector) {
    collector.collect(&Request::default(), &Response::default(), None);
}

fn subjects(collector: &MessageDataCollector) -> Vec<String> {
    collector
        .get_events()
        .get_messages(None)
        .iter()
        .map(
            |message| match message.with_headers(|headers| headers.get_header_body("Subject")) {
                Some(Some(HeaderBody::Text(subject))) => String::from_utf8(subject).expect("UTF-8"),
                other => panic!("{other:?}"),
            },
        )
        .collect()
}

#[test]
fn testCollect() {
    let logger = Arc::new(MessageLoggerListener::default());
    let mut collector = MessageDataCollector::new(logger.clone());

    logger.on_message(&create_message_event("First"));
    collect(&mut collector);

    assert_eq!(vec!["First"], subjects(&collector));
}

#[test]
fn testCollectAfterReset() {
    let logger = Arc::new(MessageLoggerListener::default());
    let mut collector = MessageDataCollector::new(logger.clone());

    logger.on_message(&create_message_event("First"));
    collect(&mut collector);

    logger.reset();
    collector.reset();

    logger.on_message(&create_message_event("Second"));
    collect(&mut collector);

    assert_eq!(vec!["Second"], subjects(&collector));
}

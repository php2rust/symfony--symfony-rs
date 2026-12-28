//! `ConsumeRemoteEventHandler` (no upstream test): finds the consumer of
//! the message type in the locator and hands it the event.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_remote_event::consumer::Consumer;
use php2rs_rustfony_remote_event::messenger::{
    ConsumeRemoteEventHandler, ConsumeRemoteEventMessage,
};
use php2rs_rustfony_remote_event::{ConsumerInterface, Event, RemoteEvent, Result};
use psr_container::ContainerInterface;
use rstest::{fixture, rstest};

#[derive(Default)]
struct RecordingConsumer {
    consumed: Mutex<Vec<Event>>,
}

impl ConsumerInterface for RecordingConsumer {
    fn consume(&self, event: &Event) -> Result<()> {
        self.consumed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(event.clone());
        Ok(())
    }
}

/// A locator with a consumer for `mailer` and a plain string for `bad`.
struct Locator {
    mailer: Arc<RecordingConsumer>,
}

impl ContainerInterface for Locator {
    fn get(&self, id: &[u8]) -> std::result::Result<Value, psr_container::Throwable> {
        match id {
            b"mailer" => Ok(Value::Object(Arc::new(Consumer::new(
                "App\\MailerConsumer",
                Arc::clone(&self.mailer) as Arc<dyn ConsumerInterface>,
            )))),
            _ => Ok(Value::from("not a consumer")),
        }
    }

    fn has(&self, id: &[u8]) -> bool {
        matches!(id, b"mailer" | b"bad")
    }
}

#[fixture]
fn consumer() -> Arc<RecordingConsumer> {
    Arc::new(RecordingConsumer::default())
}

fn event() -> RemoteEvent {
    RemoteEvent::new("event", "id", PhpArray::new())
}

#[rstest]
fn handler_hands_the_event_to_the_consumer(consumer: Arc<RecordingConsumer>) {
    let handler = ConsumeRemoteEventHandler::new(Arc::new(Locator {
        mailer: Arc::clone(&consumer),
    }));
    let message = Value::Object(Arc::new(ConsumeRemoteEventMessage::new("mailer", event())));

    let result = (handler.descriptor().get_handler())(&[message]);

    assert!(result.is_ok());
    assert_eq!(
        vec![Event::Remote(event())],
        *consumer
            .consumed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    );
}

#[rstest]
#[case::no_consumer("sms", "Unable to find a consumer for message of type \"sms\".")]
#[case::not_a_consumer(
    "bad",
    "The consumer \"string\" for message of type \"bad\" must implement \"Symfony\\Component\\RemoteEvent\\Consumer\\ConsumerInterface\"."
)]
fn handler_throws_a_logic_exception(
    consumer: Arc<RecordingConsumer>,
    #[case] r#type: &str,
    #[case] expected: &str,
) {
    let handler = ConsumeRemoteEventHandler::new(Arc::new(Locator { mailer: consumer }));

    let error = handler
        .invoke(&ConsumeRemoteEventMessage::new(r#type, event()))
        .expect_err("a LogicException");

    assert_eq!(
        (true, expected.to_owned()),
        (
            error.is_a("Symfony\\Component\\RemoteEvent\\Exception\\LogicException"),
            error.message().to_string()
        )
    );
}

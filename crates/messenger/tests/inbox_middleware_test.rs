//! Upstream: symfony/messenger Tests/Middleware/InboxMiddlewareTest.php Tests/Fixtures/DummyInbox.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::inbox::InboxInterface;
use php2rs_rustfony_messenger::middleware::{
    InboxMiddleware, Middleware, MiddlewareInterface as _, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    FlushBatchHandlersStamp, MessageIdStamp, NoAutoAckStamp, ReceivedStamp,
    SentToFailureTransportStamp, Stamp, stamp,
};
use psr_log::{ContextValue, LogLevel};

use crate::support::{
    CallbackMiddleware, DUMMY_MESSAGE, DummyInbox, RecordingLogger, dummy_message, get_stack_mock,
    same_envelope,
};

struct Fixture {
    inbox: Arc<DummyInbox>,
    logger: Arc<RecordingLogger>,
    middleware: InboxMiddleware,
}

fn set_up() -> Fixture {
    let inbox = Arc::new(DummyInbox::default());
    let logger = Arc::new(RecordingLogger::default());
    let mut inboxes = ServiceMap::<dyn InboxInterface>::default();
    inboxes.set("orders", Arc::clone(&inbox) as Arc<dyn InboxInterface>);
    let middleware = InboxMiddleware::new(
        Arc::new(inboxes),
        vec!["failed".to_owned()],
        Some(Arc::clone(&logger) as _),
    );
    Fixture {
        inbox,
        logger,
        middleware,
    }
}

impl Fixture {
    /// Handles the envelope with `getStackMock($nextIsCalled)`.
    fn handle(&self, envelope: &Envelope, next_is_called: bool) -> Envelope {
        let (stack, next) = get_stack_mock(next_is_called);
        let handled = self.middleware.handle(envelope.clone(), &*stack).unwrap();
        if let Some(next) = next {
            assert_eq!(1, next.calls.load(Ordering::SeqCst));
        }
        handled
    }

    /// `$this->logger->logs`.
    fn logs(&self) -> Vec<String> {
        self.logger
            .records()
            .into_iter()
            .map(|(level, mut message, context)| {
                for (key, value) in context {
                    let ContextValue::Value(value) = value else {
                        continue;
                    };
                    let value = php2rs_compatibility_tools::value::ops::to_string(&value).unwrap();
                    message = message.replace(&format!("{{{key}}}"), &value.to_string_lossy());
                }
                let level = match level {
                    LogLevel::Info => "info",
                    LogLevel::Warning => "warning",
                    level => panic!("unexpected level {level:?}"),
                };
                format!("{level}: {message}")
            })
            .collect()
    }
}

fn hey(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("Hey"), stamps)
}

fn id() -> Stamp {
    stamp(MessageIdStamp::new("id-1"))
}

fn received(transport: &str) -> Stamp {
    stamp(ReceivedStamp::new(transport))
}

fn recorded() -> Vec<(String, String)> {
    vec![("orders".to_owned(), "id-1".to_owned())]
}

#[test]
fn testAReceivedMessageIsRecordedBeforeItIsHandled() {
    let test = set_up();

    test.handle(&hey(vec![received("orders"), id()]), true);

    assert_eq!(recorded(), test.inbox.records());
}

#[test]
fn testTheHandlersOfAMessageRecordedAlreadyAreSkipped() {
    let test = set_up();
    let envelope = hey(vec![received("orders"), id()]);
    test.inbox.records.lock().unwrap().extend(recorded());

    assert!(same_envelope(&envelope, &test.handle(&envelope, false)));
    assert_eq!(
        vec![format!(
            "info: Skipping message {DUMMY_MESSAGE}, recorded already by the inbox of the \"orders\" transport"
        )],
        test.logs()
    );
}

#[test]
fn testADispatchedMessageIsNotRecorded() {
    let test = set_up();

    test.handle(&hey(vec![id()]), true);

    assert_eq!(0, test.inbox.records().len());
}

#[test]
fn testAMessageFromATransportWithoutInboxIsNotRecorded() {
    let test = set_up();

    test.handle(&hey(vec![received("invoices"), id()]), true);

    assert_eq!(0, test.inbox.records().len());
}

#[test]
fn testAMessageWithoutIdIsHandledWithoutBeingRecorded() {
    let test = set_up();

    test.handle(&hey(vec![received("orders")]), true);

    assert_eq!(0, test.inbox.records().len());
    assert_eq!(
        vec![format!(
            "warning: The inbox of the \"orders\" transport cannot record message {DUMMY_MESSAGE} without an id"
        )],
        test.logs()
    );
}

fn failed_on_orders(receiver: &str) -> Envelope {
    let sent = stamp(SentToFailureTransportStamp::new("orders"));
    hey(vec![sent, received(receiver), id()])
}

#[test]
fn testAMessageRetriedFromAFailureTransportIsRecordedForTheTransportItFailedOn() {
    let test = set_up();
    let envelope = failed_on_orders("failed");

    test.handle(&envelope, true);

    assert_eq!(recorded(), test.inbox.records());
    assert_eq!(
        Some("orders"),
        test.middleware.get_consumer(&envelope).as_deref()
    );
}

#[test]
fn testTheTransportItFailedOnIsTrustedOnlyFromAFailureTransport() {
    let test = set_up();
    let envelope = failed_on_orders("invoices");

    test.handle(&envelope, true);

    assert_eq!(0, test.inbox.records().len());
    assert_eq!(None, test.middleware.get_consumer(&envelope));
}

#[test]
fn testAMessageThatABatchHandlerBuffersIsForgotten() {
    let test = set_up();
    let envelope = hey(vec![received("orders"), id()]);
    let descriptor = HandlerDescriptor::closure(|_| Ok(Value::Null), PhpArray::new());
    let buffered = envelope.with_stamp(NoAutoAckStamp::new(descriptor));
    let inbox = Arc::clone(&test.inbox);
    let buffered_by_next = buffered.clone();
    let next = CallbackMiddleware::new(move |envelope, _| {
        Ok(if inbox.records().is_empty() {
            envelope
        } else {
            buffered_by_next.clone()
        })
    });

    let handled = test
        .middleware
        .handle(
            envelope,
            &StackMiddleware::of(Arc::clone(&next) as Middleware),
        )
        .unwrap();

    assert_eq!(1, next.calls());
    assert!(same_envelope(&buffered, &handled));
    assert_eq!(0, test.inbox.records().len());
}

#[test]
fn testFlushingBatchHandlersRecordsNothing() {
    let test = set_up();
    let flush = stamp(FlushBatchHandlersStamp::new(false));
    let envelope = hey(vec![received("orders"), id(), flush]);

    test.handle(&envelope, true);

    assert_eq!(0, test.inbox.records().len());
    assert_eq!(None, test.middleware.get_consumer(&envelope));
}

#[test]
fn testGetConsumer() {
    let middleware = set_up().middleware;
    let consumer = |stamps| middleware.get_consumer(&hey(stamps));

    assert_eq!(
        Some("orders"),
        consumer(vec![received("orders"), id()]).as_deref()
    );
    assert_eq!(None, consumer(vec![received("orders")]));
    assert_eq!(None, consumer(vec![id()]));
}

//! Upstream: symfony/messenger Tests/BatchDispatcherTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use php2rs_rustfony_messenger::event::MessageSentToTransportsEvent;
use php2rs_rustfony_messenger::exception::{
    BatchSendFailedException, Result, Throwable, downcast, thrown,
};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::middleware::{
    DeduplicateMiddleware, DispatchAfterCurrentBusMiddleware, DispatchOnFailureMiddleware,
    Middleware, SendMessageMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    BatchStamp, DeduplicateStamp, DelayStamp, DispatchAfterCurrentBusStamp, DispatchOnFailureStamp,
    HandledStamp, SentStamp, Stamp, TransportMessageIdStamp, TransportNamesStamp, stamp, stamp_as,
};
use php2rs_rustfony_messenger::transport::sender::{Sender, SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::{BatchDispatcher, Envelope, MessageBus, MessageBusInterface};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_lock::LockFactory;
use symfony_lock::store::InMemoryStore;

use crate::harness::{
    LateBus, RecordingBatchSender, keys, message_text, texts, transport_exception, transport_id,
};
use crate::support::{
    CallbackMiddleware, DUMMY_MESSAGE, LateSenders, SECOND_MESSAGE, dummy_message, enveloped,
    handle_middleware, second_message, senders_map, third_message,
};

const NO_HANDLER: &str = "Symfony\\Component\\Messenger\\Exception\\NoHandlerForMessageException";

/// `BatchDispatcherTestSender`.
#[derive(Default)]
struct TestSender {
    envelopes: Mutex<Vec<Envelope>>,
    /// `$failures`: the exception for this message.
    failure: Option<(&'static str, Throwable)>,
}

impl TestSender {
    fn envelopes(&self) -> Vec<Envelope> {
        self.envelopes.lock().unwrap().clone()
    }

    fn attempts(&self) -> Vec<String> {
        texts(&self.envelopes())
    }
}

impl SenderInterface for TestSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let message = message_text(envelope.get_message());
        self.envelopes.lock().unwrap().push(envelope.clone());
        match &self.failure {
            Some((failing, failure)) if *failing == message => Err(Arc::clone(failure)),
            _ => {
                let id = Value::from(format!("one-{message}"));
                Ok(envelope.with([stamp(TransportMessageIdStamp::new(id))]))
            }
        }
    }

    fn class(&self) -> String {
        "BatchDispatcherTestSender".to_owned()
    }
}

/// The arguments of `createBus()`: `DummyMessage` goes to `routing`.
#[derive(Default)]
struct Bus<'a> {
    routing: &'a [&'a str],
    senders: Vec<(&'a str, Sender)>,
    handlers: Vec<(&'a str, Vec<HandlerDescriptor>)>,
    event_dispatcher: Option<Arc<EventDispatcher>>,
    middleware: Vec<Middleware>,
}

impl Bus<'_> {
    fn create(self) -> Arc<MessageBus> {
        let container = LateSenders::default();
        for (alias, sender) in self.senders {
            container.set(alias, sender);
        }
        let routing = senders_map(&[(DUMMY_MESSAGE, self.routing)]);
        let locator = SendersLocator::new(routing, Arc::new(container));
        let mut middleware = self.middleware;
        middleware.push(Arc::new(SendMessageMiddleware::new(
            Arc::new(locator),
            self.event_dispatcher.map(|dispatcher| dispatcher as _),
            true,
        )));
        middleware.push(handle_middleware(self.handlers));
        Arc::new(MessageBus::new(middleware))
    }
}

fn batch_sender() -> Arc<RecordingBatchSender> {
    Arc::new(RecordingBatchSender::new("batch"))
}

/// A bus that sends `DummyMessage` to this batch sender.
fn batch_bus(sender: &Arc<RecordingBatchSender>) -> Arc<MessageBus> {
    Bus {
        routing: &["batch"],
        senders: vec![("batch", Arc::clone(sender) as Sender)],
        ..Bus::default()
    }
    .create()
}

/// A bus that sends `DummyMessage` to this sender.
fn one_bus(sender: &Arc<TestSender>) -> Arc<MessageBus> {
    Bus {
        routing: &["one"],
        senders: vec![("one", Arc::clone(sender) as Sender)],
        ..Bus::default()
    }
    .create()
}

fn dispatcher(bus: Arc<MessageBus>) -> BatchDispatcher {
    BatchDispatcher::new(bus)
}

fn id(envelope: &Envelope) -> Option<String> {
    match transport_id(envelope) {
        Some(Value::String(id)) => Some(id.to_string_lossy().into_owned()),
        None => None,
        Some(id) => panic!("unexpected id {id:?}"),
    }
}

fn ids(envelopes: &[Envelope]) -> Vec<Option<String>> {
    envelopes.iter().map(id).collect()
}

fn some(ids: &[&str]) -> Vec<Option<String>> {
    ids.iter().map(|&id| Some(id.to_owned())).collect()
}

fn delay(envelope: &Envelope) -> Option<i64> {
    let stamp = envelope.last_of::<DelayStamp>(DelayStamp::CLASS);
    stamp.map(|stamp| stamp.get_delay())
}

fn int_keys(keys: &[i64]) -> Vec<Key> {
    keys.iter().map(|&key| Key::from(key)).collect()
}

fn batch_failure(error: &Throwable) -> &BatchSendFailedException {
    downcast::<BatchSendFailedException>(error).unwrap()
}

/// `assertSame([$key => $failure, ...], $e->getExceptions())`.
#[track_caller]
fn assert_exceptions(expected: &[i64], failure: &Throwable, error: &BatchSendFailedException) {
    let exceptions = error.get_exceptions();
    assert_eq!(int_keys(expected), keys(exceptions));
    assert!(exceptions.iter().all(|(_, e)| Arc::ptr_eq(failure, e)));
}

#[test]
fn testEmptyBatch() {
    let sender = batch_sender();

    let envelopes = dispatcher(batch_bus(&sender)).dispatch([], &[]).unwrap();

    assert_eq!(0, envelopes.len());
    assert_eq!(0, sender.batches().len());
}

#[test]
fn testBatchSendersGetAllTheirMessagesAtOnce() {
    let sender = batch_sender();
    let delayed = enveloped(dummy_message("b"), vec![stamp(DelayStamp::new(1000))]);

    let envelopes = dispatcher(batch_bus(&sender))
        .dispatch([dummy_message("a"), delayed], &[])
        .unwrap();

    let batches = sender.batches();
    assert_eq!(1, batches.len());
    assert_eq!(int_keys(&[0, 1]), keys(&batches[0]));
    let first = &batches[0][0].1;
    let sent = first.last_of::<SentStamp>(SentStamp::CLASS).unwrap();
    assert_eq!(RecordingBatchSender::CLASS, sent.get_sender_class());
    assert_eq!(Some("batch"), sent.get_sender_alias().as_deref());
    assert!(first.last(BatchStamp::CLASS).is_none());
    assert_eq!(Some(1000), delay(&batches[0][1].1));
    assert_eq!(some(&["batch-a", "batch-b"]), ids(&envelopes));
    assert!(envelopes[0].last(BatchStamp::CLASS).is_none());
}

#[test]
fn testStampsAreAddedToEveryMessage() {
    let sender = batch_sender();

    dispatcher(batch_bus(&sender))
        .dispatch(
            [dummy_message("a"), dummy_message("b")],
            &[stamp(DelayStamp::new(500))],
        )
        .unwrap();

    let batches = sender.batches();
    assert_eq!(Some(500), delay(&batches[0][0].1));
    assert_eq!(Some(500), delay(&batches[0][1].1));
}

#[test]
fn testOtherSendersSendTheirMessagesOneByOne() {
    let sender = Arc::new(TestSender::default());

    let envelopes = dispatcher(one_bus(&sender))
        .dispatch([dummy_message("a"), dummy_message("b")], &[])
        .unwrap();

    assert_eq!(vec!["a", "b"], sender.attempts());
    assert_eq!(some(&["one-a", "one-b"]), ids(&envelopes));
}

#[test]
fn testMessagesWithoutSendersAreHandledWhileTheyGoThroughTheBus() {
    let sender = batch_sender();
    let outcomes: Arc<Mutex<Vec<usize>>> = Arc::default();
    let (seen, batches) = (Arc::clone(&outcomes), Arc::clone(&sender));
    let handler = HandlerDescriptor::closure(
        move |_| {
            seen.lock().unwrap().push(batches.batches().len());
            Ok(Value::Null)
        },
        PhpArray::new(),
    );
    let bus = Bus {
        routing: &["batch"],
        senders: vec![("batch", Arc::clone(&sender) as Sender)],
        handlers: vec![(SECOND_MESSAGE, vec![handler])],
        ..Bus::default()
    }
    .create();

    let envelopes = dispatcher(bus)
        .dispatch(
            [dummy_message("a"), second_message(), dummy_message("b")],
            &[],
        )
        .unwrap();

    // the message is outcomes before the batch is sent
    assert_eq!(vec![0], *outcomes.lock().unwrap());
    let batches = sender.batches();
    assert_eq!(1, batches.len());
    assert_eq!(int_keys(&[0, 2]), keys(&batches[0]));
    assert!(envelopes[1].last(HandledStamp::CLASS).is_some());
    assert!(envelopes[1].last(SentStamp::CLASS).is_none());
}

#[test]
fn testNothingIsSentWhenAMessageFailsToGoThroughTheBus() {
    let sender = batch_sender();

    let error = dispatcher(batch_bus(&sender))
        .dispatch(
            [dummy_message("a"), second_message(), dummy_message("b")],
            &[],
        )
        .expect_err("An exception should have been thrown.");

    assert_eq!(NO_HANDLER, error.class());
    assert_eq!(0, sender.batches().len());
}

#[test]
fn testEachTransportGetsTheEnvelopeReturnedByThePreviousOne() {
    let sender = Arc::new(TestSender::default());
    let bus = Bus {
        routing: &["batch", "one"],
        senders: vec![
            ("batch", batch_sender() as Sender),
            ("one", Arc::clone(&sender) as Sender),
        ],
        ..Bus::default()
    }
    .create();

    let envelopes = dispatcher(bus).dispatch([dummy_message("a")], &[]).unwrap();

    let received = &sender.envelopes()[0];
    assert_eq!(Some("batch-a"), id(received).as_deref());
    let aliases: Vec<_> = received
        .all_of(SentStamp::CLASS)
        .iter()
        .filter_map(stamp_as::<SentStamp>)
        .map(|stamp| stamp.get_sender_alias().clone())
        .collect();
    assert_eq!(some(&["batch", "one"]), aliases);
    let ids: Vec<_> = envelopes[0]
        .all_of(TransportMessageIdStamp::CLASS)
        .iter()
        .filter_map(stamp_as::<TransportMessageIdStamp>)
        .map(|stamp| stamp.get_id().clone())
        .collect();
    assert_eq!(vec![Value::from("batch-a"), Value::from("one-a")], ids);
}

/// What a listener of `MessageSentToTransportsEvent` gives for each event.
type Events = Arc<Mutex<Vec<String>>>;

fn listening(
    describe: fn(&MessageSentToTransportsEvent) -> String,
) -> (Arc<EventDispatcher>, Events) {
    let events = Events::default();
    let seen = Arc::clone(&events);
    let dispatcher = Arc::new(EventDispatcher::new());
    let listener = Listener::closure(move |event, _, _| {
        if let Some(event) = event.downcast_ref::<MessageSentToTransportsEvent>() {
            seen.lock().unwrap().push(describe(event));
        }
        Ok(())
    });
    dispatcher
        .add_listener(MessageSentToTransportsEvent::CLASS, listener, 0)
        .unwrap();
    (dispatcher, events)
}

#[test]
fn testMessageSentToTransportsEventIsDispatchedOnceTheMessageIsSent() {
    let (event_dispatcher, events) = listening(|event| {
        let senders: Vec<_> = event.get_senders().iter().map(|(name, _)| name).collect();
        format!("{:?} {senders:?}", id(event.get_envelope()))
    });
    let bus = Bus {
        routing: &["batch"],
        senders: vec![("batch", batch_sender() as Sender)],
        event_dispatcher: Some(event_dispatcher),
        ..Bus::default()
    }
    .create();

    dispatcher(bus)
        .dispatch([dummy_message("a"), dummy_message("b")], &[])
        .unwrap();

    assert_eq!(
        vec![
            "Some(\"batch-a\") [\"batch\"]",
            "Some(\"batch-b\") [\"batch\"]",
        ],
        *events.lock().unwrap()
    );
}

#[test]
fn testPartialFailure() {
    let (event_dispatcher, events) =
        listening(|event| message_text(event.get_envelope().get_message()));
    let failure = transport_exception("Refused.");
    let mut batch_sender = RecordingBatchSender::new("batch");
    batch_sender.failures = vec![(1.into(), Arc::clone(&failure))];
    let sender = Arc::new(TestSender::default());
    let bus = Bus {
        routing: &["batch", "one"],
        senders: vec![
            ("batch", Arc::new(batch_sender) as Sender),
            ("one", Arc::clone(&sender) as Sender),
        ],
        event_dispatcher: Some(event_dispatcher),
        ..Bus::default()
    }
    .create();

    let error = dispatcher(bus)
        .dispatch(
            [dummy_message("a"), dummy_message("b"), dummy_message("c")],
            &[],
        )
        .expect_err("An exception should have been thrown.");

    assert_eq!(
        "Sending 1 message of the batch failed: Refused.",
        error.message().to_string_lossy()
    );
    assert!(Arc::ptr_eq(&failure, &error.previous().unwrap()));
    let failed = batch_failure(&error);
    assert_exceptions(&[1], &failure, failed);
    assert_eq!(int_keys(&[0, 2]), keys(failed.get_envelopes()));
    assert_eq!(Some("one-c"), id(&failed.get_envelopes()[1].1).as_deref());
    // a message that failed is not sent to the next transport
    assert_eq!(vec!["a", "c"], sender.attempts());
    assert_eq!(vec!["a", "c"], *events.lock().unwrap());
}

#[test]
fn testSendingOneByOneStopsAtTheFirstFailure() {
    let failure = transport_exception("Down.");
    let sender = Arc::new(TestSender {
        failure: Some(("b", Arc::clone(&failure))),
        ..TestSender::default()
    });

    let error = dispatcher(one_bus(&sender))
        .dispatch(
            [dummy_message("a"), dummy_message("b"), dummy_message("c")],
            &[],
        )
        .expect_err("An exception should have been thrown.");

    assert_eq!(vec!["a", "b"], sender.attempts());
    let failed = batch_failure(&error);
    assert_exceptions(&[1, 2], &failure, failed);
    assert_eq!(int_keys(&[0]), keys(failed.get_envelopes()));
    assert_eq!(
        "Sending 2 messages of the batch failed: Down.",
        error.message().to_string_lossy()
    );
}

#[test]
fn testAFailingSenderFailsAllItsMessagesWithoutStoppingTheOthers() {
    let failure = transport_exception("Down.");
    let mut batch_sender = RecordingBatchSender::new("batch");
    batch_sender.exception = Some(Arc::clone(&failure));
    let sender = Arc::new(TestSender::default());
    let bus = Bus {
        routing: &["batch"],
        senders: vec![
            ("batch", Arc::new(batch_sender) as Sender),
            ("one", Arc::clone(&sender) as Sender),
        ],
        ..Bus::default()
    }
    .create();
    let to_one = stamp(TransportNamesStamp::new(["one"]));

    let error = dispatcher(bus)
        .dispatch(
            [
                dummy_message("a"),
                enveloped(dummy_message("b"), vec![to_one]),
                dummy_message("c"),
            ],
            &[],
        )
        .expect_err("An exception should have been thrown.");

    let failed = batch_failure(&error);
    assert_exceptions(&[0, 2], &failure, failed);
    assert_eq!(int_keys(&[1]), keys(failed.get_envelopes()));
    assert_eq!(vec!["b"], sender.attempts());
}

/// A bus with `DispatchAfterCurrentBusMiddleware` whose handler of
/// `SecondMessage` is `handler($bus)`.
fn delaying_bus(
    sender: &Arc<TestSender>,
    handler: impl Fn(BatchDispatcher) -> Result<()> + Send + Sync + 'static,
) -> Arc<MessageBus> {
    let late = LateBus::default();
    let handler_bus = late.clone();
    let handler = HandlerDescriptor::closure(
        move |_| {
            handler(BatchDispatcher::new(Arc::new(handler_bus.clone())))?;
            Ok(Value::Null)
        },
        PhpArray::new(),
    );
    let bus = Bus {
        routing: &["one"],
        senders: vec![("one", Arc::clone(sender) as Sender)],
        handlers: vec![(SECOND_MESSAGE, vec![handler])],
        middleware: vec![Arc::new(DispatchAfterCurrentBusMiddleware::new())],
        ..Bus::default()
    }
    .create();
    late.set(&bus);
    bus
}

fn after_current_bus() -> Stamp {
    stamp(DispatchAfterCurrentBusStamp::new())
}

#[test]
fn testMessagesDispatchedOnceTheBatchIsOverAreSentOnTheirOwn() {
    let sender = Arc::new(TestSender::default());
    let attempts_while_handling: Arc<Mutex<Option<usize>>> = Arc::default();
    let (seen, attempts) = (Arc::clone(&attempts_while_handling), Arc::clone(&sender));
    let bus = delaying_bus(&sender, move |batch| {
        batch.dispatch([dummy_message("a")], &[after_current_bus()])?;
        *seen.lock().unwrap() = Some(attempts.attempts().len());
        Ok(())
    });

    bus.dispatch(second_message(), vec![]).unwrap();

    assert_eq!(Some(0), *attempts_while_handling.lock().unwrap());
    assert_eq!(vec!["a"], sender.attempts());
}

#[test]
fn testMessagesDispatchedAfterAFailedBatchAreSentOnTheirOwn() {
    let sender = Arc::new(TestSender::default());
    let bus = delaying_bus(&sender, |batch| {
        let delayed = enveloped(dummy_message("a"), vec![after_current_bus()]);
        let error = batch
            .dispatch([delayed, third_message()], &[])
            .expect_err("the third message has no handler");
        assert_eq!(NO_HANDLER, error.class());
        Ok(())
    });

    bus.dispatch(second_message(), vec![]).unwrap();

    assert_eq!(vec!["a"], sender.attempts());
}

#[test]
fn testRunSendsTheMessagesTheCallbackDispatched() {
    let sender = batch_sender();
    let mut dispatched = Vec::new();

    let envelopes = dispatcher(batch_bus(&sender))
        .run(|bus| {
            dispatched.push(bus.dispatch(dummy_message("a"), vec![])?);
            let delay = stamp(DelayStamp::new(1000));
            dispatched.push(bus.dispatch(dummy_message("b"), vec![delay])?);
            Ok(())
        })
        .unwrap();

    assert!(dispatched[0].last(SentStamp::CLASS).is_some());
    // the bus returns the envelopes before they are sent
    assert_eq!(None, id(&dispatched[0]));
    assert!(dispatched[0].last(BatchStamp::CLASS).is_none());
    let batches = sender.batches();
    assert_eq!(1, batches.len());
    assert_eq!(Some(1000), delay(&batches[0][1].1));
    assert_eq!(some(&["batch-a", "batch-b"]), ids(&envelopes));
}

#[test]
fn testRunSendsNothingWhenTheCallbackThrows() {
    let sender = batch_sender();
    let exception = thrown("RuntimeException", "Failed.");

    let error = dispatcher(batch_bus(&sender))
        .run(|bus| {
            bus.dispatch(dummy_message("a"), vec![])?;
            Err(Arc::clone(&exception))
        })
        .expect_err("An exception should have been thrown.");

    assert!(Arc::ptr_eq(&exception, &error));
    assert_eq!(0, sender.batches().len());
}

#[test]
fn testRunLeavesOutTheMessagesThatFailedToGoThroughTheBus() {
    let sender = batch_sender();
    let fail_on_the_way_back = CallbackMiddleware::new(|envelope, stack| {
        let envelope = stack.next().handle(envelope, stack)?;
        if message_text(envelope.get_message()) == "boom" {
            return Err(thrown(
                "RuntimeException",
                "Failed after sending was deferred.",
            ));
        }
        Ok(envelope)
    });
    let bus = Bus {
        routing: &["batch"],
        senders: vec![("batch", Arc::clone(&sender) as Sender)],
        middleware: vec![fail_on_the_way_back],
        ..Bus::default()
    }
    .create();

    let envelopes = dispatcher(bus)
        .run(|bus| {
            bus.dispatch(dummy_message("a"), vec![])?;
            bus.dispatch(dummy_message("boom"), vec![])
                .expect_err("the middleware throws");
            bus.dispatch(dummy_message("b"), vec![])?;
            Ok(())
        })
        .unwrap();

    let batches = sender.batches();
    let sent = batches[0].iter().map(|(_, envelope)| envelope);
    assert_eq!(vec!["a", "b"], texts(sent));
    assert_eq!(int_keys(&[0, 1]), keys(&batches[0]));
    assert_eq!(some(&["batch-a", "batch-b"]), ids(&envelopes));
}

#[test]
fn testTheBusGivenToTheCallbackSendsRightAwayOnceTheBatchIsOver() {
    let sender = Arc::new(TestSender::default());
    let mut batch_bus: Option<Arc<dyn MessageBusInterface>> = None;
    dispatcher(one_bus(&sender))
        .run(|bus| {
            batch_bus = Some(Arc::clone(bus));
            Ok(())
        })
        .unwrap();

    let envelope = batch_bus
        .unwrap()
        .dispatch(dummy_message("late"), vec![])
        .unwrap();

    assert_eq!(vec!["late"], sender.attempts());
    assert_eq!(Some("one-late"), id(&envelope).as_deref());
}

#[test]
fn testEachMessageKeepsItsSenderOrderWhenRoutesOverlap() {
    let failure = transport_exception("Refused.");
    let mut batch_sender = RecordingBatchSender::new("batch");
    batch_sender.failures = vec![(1.into(), Arc::clone(&failure))];
    let batch_sender = Arc::new(batch_sender);
    let sender = Arc::new(TestSender::default());
    let bus = Bus {
        routing: &["batch", "one"],
        senders: vec![
            ("batch", Arc::clone(&batch_sender) as Sender),
            ("one", Arc::clone(&sender) as Sender),
        ],
        ..Bus::default()
    }
    .create();

    let only_one = stamp(TransportNamesStamp::new(vec!["one".to_owned()]));
    let error = dispatcher(bus)
        .dispatch(
            [
                enveloped(dummy_message("a"), vec![only_one]),
                dummy_message("b"),
                dummy_message("c"),
            ],
            &[],
        )
        .expect_err("An exception should have been thrown.");

    assert_exceptions(&[1], &failure, batch_failure(&error));
    assert_eq!(vec!["a", "c"], sender.attempts());
    assert_eq!(Some("batch-c"), id(&sender.envelopes()[1]).as_deref());
    assert_eq!(1, batch_sender.batches().len());
}

/// `new DeduplicateMiddleware(new LockFactory(new InMemoryStore()))`.
fn deduplicate() -> Middleware {
    Arc::new(DeduplicateMiddleware::new(LockFactory::new(Arc::new(
        InMemoryStore::new(),
    ))))
}

fn with_key(message: &str) -> Object {
    let deduplicate = stamp(DeduplicateStamp::new("key"));
    enveloped(dummy_message(message), vec![deduplicate])
}

/// `provideDispatchesThatSendNothing()`.
#[rstest]
#[case::the_transport_fails(vec![], Some("The transport is down."))]
#[case::another_message_fails_to_go_through_the_bus(vec![second_message()], None)]
fn testMessagesThatAreNotSentCanBeDispatchedAgain(
    #[case] other_messages: Vec<Object>,
    #[case] exception: Option<&str>,
) {
    let mut failing = RecordingBatchSender::new("batch");
    failing.exception = exception.map(transport_exception);
    let sender = batch_sender();
    let senders = Arc::new(LateSenders::default());
    senders.set("batch", Arc::new(failing) as Sender);
    let locator = SendersLocator::new(
        senders_map(&[(DUMMY_MESSAGE, &["batch"])]),
        Arc::clone(&senders) as _,
    );
    let dispatcher = dispatcher(Arc::new(MessageBus::new(vec![
        deduplicate(),
        Arc::new(SendMessageMiddleware::new(Arc::new(locator), None, true)),
        handle_middleware(vec![]),
    ])));

    let message = with_key("a");
    dispatcher
        .dispatch(
            std::iter::once(Arc::clone(&message)).chain(other_messages),
            &[],
        )
        .expect_err("An exception should have been thrown.");

    senders.set("batch", Arc::clone(&sender) as Sender);
    dispatcher.dispatch([Arc::clone(&message)], &[]).unwrap();
    assert_eq!(1, sender.batches().len());

    dispatcher.dispatch([message], &[]).unwrap();
    assert_eq!(1, sender.batches().len());
}

#[test]
fn testFailedMessagesCanBeDispatchedAgainWhenASentListenerThrows() {
    let events = Arc::new(EventDispatcher::new());
    let listener =
        Listener::closure(|_, _, _| Err(Box::new(std::io::Error::other("Listener failed."))));
    events
        .add_listener(MessageSentToTransportsEvent::CLASS, listener.clone(), 0)
        .unwrap();
    let mut sender = RecordingBatchSender::new("batch");
    sender.failures = vec![(1.into(), transport_exception("Refused."))];
    let sender = Arc::new(sender);
    let bus = Bus {
        routing: &["batch"],
        senders: vec![("batch", Arc::clone(&sender) as Sender)],
        event_dispatcher: Some(Arc::clone(&events)),
        middleware: vec![deduplicate()],
        ..Bus::default()
    }
    .create();
    let dispatcher = dispatcher(bus);
    let message = with_key("b");

    let error = dispatcher
        .dispatch([dummy_message("a"), Arc::clone(&message)], &[])
        .expect_err("An exception should have been thrown.");
    assert_eq!("Listener failed.", error.message().to_string_lossy());

    events
        .remove_listener(MessageSentToTransportsEvent::CLASS, &listener)
        .unwrap();
    // `$sender->failures = []`: the failure is for the second message of a
    // batch, and this batch has one
    dispatcher.dispatch([message], &[]).unwrap();

    assert_eq!(2, sender.batches().len());
}

#[test]
fn testFailureMessagesAreDispatchedForTheMessagesThatFailedToBeSent() {
    let mut sender = RecordingBatchSender::new("batch");
    sender.failures = vec![(1.into(), transport_exception("Too large."))];
    let handled = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&handled);
    let count = HandlerDescriptor::closure(
        move |_| {
            *counter.lock().unwrap() += 1;
            Ok(Value::Null)
        },
        PhpArray::new(),
    );
    let failure_bus = Bus {
        handlers: vec![(SECOND_MESSAGE, vec![count])],
        ..Bus::default()
    }
    .create();
    let bus = Bus {
        routing: &["batch"],
        senders: vec![("batch", Arc::new(sender) as Sender)],
        middleware: vec![Arc::new(DispatchOnFailureMiddleware::new(
            failure_bus,
            None,
        ))],
        ..Bus::default()
    }
    .create();

    let error = dispatcher(bus)
        .dispatch(
            [dummy_message("a"), dummy_message("b")],
            &[stamp(DispatchOnFailureStamp::new(second_message()))],
        )
        .expect_err("An exception should have been thrown.");

    batch_failure(&error);
    assert_eq!(1, *handled.lock().unwrap());
}

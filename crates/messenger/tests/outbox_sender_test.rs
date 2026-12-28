//! Upstream: symfony/messenger Tests/Transport/Sender/OutboxSenderTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::reflection::Visibility;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{BatchSendFailedException, Result, Throwable, downcast};
use php2rs_rustfony_messenger::stamp::{
    DelayStamp, ErrorDetailsStamp, OutboxStamp, RedeliveryStamp, SENDER_STAMP_INTERFACE,
    STAMP_INTERFACE, SentToFailureTransportStamp, Stamp, TransportMessageIdStamp, stamp,
};
use php2rs_rustfony_messenger::transport::outbox_sender::OutboxSender;
use php2rs_rustfony_messenger::transport::receiver::ReceiverInterface as _;
use php2rs_rustfony_messenger::transport::sender::{
    BatchSenderInterface as _, KeyedEnvelopes, Sender, SenderInterface,
};
use php2rs_rustfony_messenger::transport::serialization::class_model::ClassModel;
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, Serializer, SerializerInterface,
};
use rstest::rstest;

use crate::harness::{
    DUMMY_SENDER_STAMP, RecordingBatchSender, ValueStamp, in_memory, keys, message_text, received,
    stamp_values, texts, transport_exception, transport_id,
};
use crate::php_serializer_test::load_fixtures;
use crate::serializer_test::{DUMMY, object};
use crate::support::{Plain, dummy_message};

/// `createMock(SenderInterface::class)` whose `send()` is never called.
struct NeverSender;

impl SenderInterface for NeverSender {
    fn send(&self, _envelope: Envelope) -> Result<Envelope> {
        panic!("send() must not be called");
    }

    fn class(&self) -> String {
        "MockObject_SenderInterface".to_owned()
    }
}

fn outbox_sender(target: Sender, outbox: Sender) -> OutboxSender {
    OutboxSender::new(target, outbox, "orders", "outbox", None)
}

fn message(text: &str, stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message(text), stamps)
}

fn outbox_stamp() -> Stamp {
    stamp(OutboxStamp::new("orders", PhpArray::new()))
}

fn redelivery() -> Stamp {
    stamp(RedeliveryStamp::new(1, None))
}

fn message_id_stamp(id: Value) -> Stamp {
    stamp(TransportMessageIdStamp::new(id))
}

/// `$envelope->last(OutboxStamp::class)?->getTransportName()`.
fn outbox_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<OutboxStamp>(OutboxStamp::CLASS)
        .map(|stamp| stamp.get_transport_name().to_owned())
}

fn delay(envelope: &Envelope) -> Option<i64> {
    let stamp = envelope.last_of::<DelayStamp>(DelayStamp::CLASS);
    stamp.map(|stamp| stamp.get_delay())
}

fn batch(messages: Vec<(&str, Envelope)>) -> KeyedEnvelopes {
    let messages = messages.into_iter();
    messages.map(|(key, e)| (Key::from(key), e)).collect()
}

/// `$envelopes[$key]`.
fn at<'a>(envelopes: &'a [(Key, Envelope)], key: &str) -> &'a Envelope {
    let entry = envelopes.iter().find(|(k, _)| *k == Key::from(key));
    entry.map(|(_, envelope)| envelope).unwrap()
}

/// The keys, sorted.
fn sorted_keys<T>(entries: &[(Key, T)]) -> Vec<String> {
    let mut names: Vec<_> = entries
        .iter()
        .map(|(key, _)| String::from_utf8_lossy(&key.bytes()).into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn testItStoresANewMessageInTheOutbox() {
    let outbox = in_memory(None, None);

    let envelope = outbox_sender(Arc::new(NeverSender), Arc::clone(&outbox) as Sender)
        .send(message("Hey", vec![]))
        .unwrap();

    let stored = outbox.get_sent().unwrap();
    assert_eq!(1, stored.len());
    assert_eq!(Some("orders"), outbox_name(&stored[0]).as_deref());
    assert_eq!(None, outbox_name(&envelope));
    assert_eq!(Some(Value::Int(1)), transport_id(&envelope));
}

#[test]
fn testItForwardsAMessageReceivedFromTheOutboxToTheTarget() {
    let target = in_memory(None, None);
    let stamps = vec![
        outbox_stamp(),
        message_id_stamp(Value::Int(42)),
        received("outbox"),
    ];
    let received = message("Hey", stamps);

    let envelope = outbox_sender(Arc::clone(&target) as Sender, Arc::new(NeverSender))
        .send(received.clone())
        .unwrap();

    let forwarded = target.get_sent().unwrap();
    assert_eq!(1, forwarded.len());
    assert_eq!(None, outbox_name(&forwarded[0]));
    assert!(Arc::ptr_eq(
        received.get_message(),
        forwarded[0].get_message()
    ));
    assert_eq!(None, outbox_name(&envelope));
    // the relay worker acks the returned envelope on the outbox transport
    assert_eq!(Some(Value::Int(42)), transport_id(&envelope));
}

#[test]
fn testItForwardsWithoutTheStampsAddedWhileInTheOutbox() {
    let target = in_memory(None, None);
    let stamps = vec![
        outbox_stamp(),
        stamp(DelayStamp::new(1000)),
        stamp(RedeliveryStamp::new(2, None)),
        stamp(ErrorDetailsStamp::new(
            "Exception",
            Value::Int(0),
            "relay failed",
            None,
        )),
        stamp(SentToFailureTransportStamp::new("outbox")),
        received("outbox"),
    ];

    let envelope = outbox_sender(Arc::clone(&target) as Sender, Arc::new(NeverSender))
        .send(message("Hey", stamps))
        .unwrap();

    let sent = target.get_sent().unwrap();
    for class in [
        OutboxStamp::CLASS,
        DelayStamp::CLASS,
        RedeliveryStamp::CLASS,
        ErrorDetailsStamp::CLASS,
        SentToFailureTransportStamp::CLASS,
    ] {
        assert!(
            sent[0].last(class).is_none(),
            "{class} must not reach the target"
        );
        assert!(envelope.last(class).is_none());
    }
}

#[rstest]
#[case::php_serializer(Arc::new(PhpSerializer::new()) as Arc<dyn SerializerInterface>)]
#[case::symfony_serializer(Arc::new(Serializer::create().unwrap()) as Arc<dyn SerializerInterface>)]
fn testItGivesTheSenderStampsStoredWithTheMessageToTheTarget(
    #[case] serializer: Arc<dyn SerializerInterface>,
) {
    load_fixtures();
    ClassModel::new(DUMMY_SENDER_STAMP)
        .implements(SENDER_STAMP_INTERFACE)
        .implements(STAMP_INTERFACE)
        .promoted(Visibility::Private, "string", "option")
        .getter("getOption", "string", "option")
        .declare();
    let target = in_memory(None, None);
    let outbox = in_memory(Some(serializer), None);
    let sender = outbox_sender(Arc::clone(&target) as Sender, Arc::clone(&outbox) as Sender);

    let stamps = vec![ValueStamp::dummy_sender("a"), ValueStamp::dummy_sender("b")];
    let hey = object(&DUMMY, &[("message", "Hey")]);
    sender.send(Envelope::new(hey, stamps)).unwrap();
    sender.send(outbox.get(None).unwrap()[0].clone()).unwrap();

    assert_eq!(
        vec!["a", "b"],
        stamp_values(&target.get_sent().unwrap()[0], DUMMY_SENDER_STAMP)
    );
}

#[test]
fn testTheNewMessagesOfABatchKeepTheirSenderStamps() {
    load_fixtures();
    let target = in_memory(None, None);
    let outbox = Arc::new(RecordingBatchSender::new("outbox"));
    let sender = outbox_sender(Arc::clone(&target) as Sender, Arc::clone(&outbox) as Sender);
    let serializer = PhpSerializer::new();

    let stamps = vec![ValueStamp::dummy_sender("a")];
    sender
        .send_batch(batch(vec![("a", message("a", stamps))]))
        .unwrap();
    let encoded = serializer.encode(at(&outbox.batches()[0], "a")).unwrap();
    sender.send(serializer.decode(&encoded).unwrap()).unwrap();

    assert_eq!(
        vec!["a"],
        stamp_values(&target.get_sent().unwrap()[0], DUMMY_SENDER_STAMP)
    );
}

/// Relays a message whose stamps of `class` are `[new \ArrayObject()]`.
fn assert_refuses_an_array_object(class: &str) {
    let target = in_memory(None, None);
    let object = Value::Object(Arc::new(Plain("ArrayObject")));
    let stamps = base64::encode(&serialize(&Value::Array(PhpArray::list([object]))));
    let mut sender_stamps = PhpArray::new();
    sender_stamps.insert(class, Value::from(stamps));
    let stamps = vec![
        stamp(OutboxStamp::new("orders", sender_stamps)),
        received("outbox"),
    ];

    let error = outbox_sender(Arc::clone(&target) as Sender, in_memory(None, None))
        .send(message("Hey", stamps))
        .expect_err("A stamp that is not a sender stamp must not be restored.");

    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException",
        error.class()
    );
    assert_eq!(
        format!("The outbox stamp of the message carries invalid \"{class}\" stamps."),
        error.message().to_string_lossy()
    );
    assert_eq!(0, target.get_sent().unwrap().len());
}

#[test]
fn testOnlySenderStampsAreRestored() {
    assert_refuses_an_array_object("ArrayObject");
}

#[test]
fn testASenderStampIsRestoredWithoutAnyOtherClass() {
    assert_refuses_an_array_object(DUMMY_SENDER_STAMP);
}

#[test]
fn testItSendsARedeliveredMessageToTheTargetDirectly() {
    let target = in_memory(None, None);
    let stamps = vec![redelivery(), stamp(DelayStamp::new(1000))];

    let envelope = outbox_sender(Arc::clone(&target) as Sender, Arc::new(NeverSender))
        .send(message("Hey", stamps))
        .unwrap();

    let sent = target.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert!(sent[0].last(RedeliveryStamp::CLASS).is_some());
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&sent[0]));
    assert_eq!(Some(1000), delay(&sent[0]));
    assert_eq!(None, outbox_name(&envelope));
    assert_eq!(Some(Value::Int(1)), transport_id(&envelope));
}

#[test]
fn testItStoresTheNewMessagesOfABatchInTheOutboxWithOneBatch() {
    let outbox = Arc::new(RecordingBatchSender::new("outbox"));

    let envelopes = outbox_sender(Arc::new(NeverSender), Arc::clone(&outbox) as Sender)
        .send_batch(batch(vec![
            ("a", message("a", vec![])),
            ("b", message("b", vec![stamp(DelayStamp::new(1000))])),
        ]))
        .unwrap();

    let batches = outbox.batches();
    assert_eq!(1, batches.len());
    let names = [Key::from("a"), Key::from("b")];
    assert_eq!(names, *keys(&batches[0]));
    assert_eq!(Some("orders"), outbox_name(at(&batches[0], "a")).as_deref());
    assert_eq!(Some("orders"), outbox_name(at(&batches[0], "b")).as_deref());
    assert_eq!(Some(1000), delay(at(&batches[0], "b")));
    assert_eq!(names, *keys(&envelopes));
    for (name, id) in [("a", "outbox-a"), ("b", "outbox-b")] {
        assert_eq!(None, outbox_name(at(&envelopes, name)));
        assert_eq!(Some(Value::from(id)), transport_id(at(&envelopes, name)));
    }
}

#[test]
fn testItSendsTheRelayedAndRedeliveredMessagesOfABatchToTheTargetOneByOne() {
    let target = in_memory(None, None);
    let outbox = Arc::new(RecordingBatchSender::new("outbox"));
    let relayed = vec![
        outbox_stamp(),
        stamp(DelayStamp::new(1000)),
        message_id_stamp(Value::Int(42)),
        received("outbox"),
    ];

    let envelopes = outbox_sender(Arc::clone(&target) as Sender, Arc::clone(&outbox) as Sender)
        .send_batch(batch(vec![
            ("relayed", message("relayed", relayed)),
            ("new", message("new", vec![])),
            ("redelivered", message("redelivered", vec![redelivery()])),
        ]))
        .unwrap();

    let batches: Vec<_> = outbox.batches().iter().map(|batch| keys(batch)).collect();
    assert_eq!(vec![vec![Key::from("new")]], batches);
    let sent = target.get_sent().unwrap();
    assert_eq!(vec!["relayed", "redelivered"], texts(&sent));
    assert_eq!(None, outbox_name(&sent[0]));
    assert_eq!(None, delay(&sent[0]));
    assert_eq!(
        vec!["new", "redelivered", "relayed"],
        sorted_keys(&envelopes)
    );
    let id = |name| transport_id(at(&envelopes, name));
    assert_eq!(Some(Value::Int(42)), id("relayed"));
    assert_eq!(Some(Value::from("outbox-new")), id("new"));
    assert_eq!(None, outbox_name(at(&envelopes, "new")));
    assert_eq!(Some(Value::Int(2)), id("redelivered"));
}

/// An outbox that cannot send batches: its message ids have the name of
/// the outbox stamp.
#[derive(Default)]
struct OneByOneOutbox(Mutex<usize>);

impl SenderInterface for OneByOneOutbox {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        *self.0.lock().unwrap() += 1;
        let name = outbox_name(&envelope).unwrap_or_default();
        let id = format!("{name}-{}", message_text(envelope.get_message()));
        Ok(envelope.with([message_id_stamp(Value::from(id))]))
    }

    fn class(&self) -> String {
        "MockObject_SenderInterface".to_owned()
    }
}

#[test]
fn testItStoresABatchOneByOneWhenTheOutboxCannotSendBatches() {
    let outbox = Arc::new(OneByOneOutbox::default());

    let envelopes = outbox_sender(Arc::new(NeverSender), Arc::clone(&outbox) as Sender)
        .send_batch(batch(vec![
            ("a", message("a", vec![])),
            ("b", message("b", vec![])),
        ]))
        .unwrap();

    assert_eq!(2, *outbox.0.lock().unwrap());
    assert_eq!([Key::from("a"), Key::from("b")], *keys(&envelopes));
    let id = |name| transport_id(at(&envelopes, name));
    assert_eq!(Some(Value::from("orders-a")), id("a"));
    assert_eq!(Some(Value::from("orders-b")), id("b"));
    assert_eq!(None, outbox_name(at(&envelopes, "a")));
}

fn batch_failure(error: &Throwable) -> &BatchSendFailedException {
    downcast::<BatchSendFailedException>(error).unwrap()
}

#[test]
fn testItReportsTheMessagesTheOutboxFailedToStore() {
    let target = in_memory(None, None);
    let failure = transport_exception("Refused.");
    let mut outbox = RecordingBatchSender::new("outbox");
    outbox.failures = vec![("b".into(), Arc::clone(&failure))];

    let error = outbox_sender(Arc::clone(&target) as Sender, Arc::new(outbox))
        .send_batch(batch(vec![
            ("a", message("a", vec![])),
            ("b", message("b", vec![])),
            ("redelivered", message("redelivered", vec![redelivery()])),
        ]))
        .expect_err("An exception should have been thrown.");

    let failed = batch_failure(&error);
    assert_eq!([Key::from("b")], *keys(failed.get_exceptions()));
    assert!(Arc::ptr_eq(&failure, &failed.get_exceptions()[0].1));
    assert_eq!(
        vec!["a", "redelivered"],
        sorted_keys(failed.get_envelopes())
    );
    let stored = at(failed.get_envelopes(), "a");
    assert_eq!(Some(Value::from("outbox-a")), transport_id(stored));
    assert_eq!(None, outbox_name(stored));
    assert_eq!(1, target.get_sent().unwrap().len());
}

#[test]
fn testNothingIsSentWhenTheOutboxFailsToStoreTheBatch() {
    let failure = transport_exception("Down.");
    let mut outbox = RecordingBatchSender::new("outbox");
    outbox.exception = Some(Arc::clone(&failure));

    let error = outbox_sender(Arc::new(NeverSender), Arc::new(outbox))
        .send_batch(batch(vec![
            ("a", message("a", vec![])),
            ("redelivered", message("redelivered", vec![redelivery()])),
        ]))
        .expect_err("An exception should have been thrown.");

    assert!(Arc::ptr_eq(&failure, &error));
}

/// A target that always throws, and its number of calls.
struct FailingTarget(Throwable, Mutex<usize>);

impl SenderInterface for FailingTarget {
    fn send(&self, _envelope: Envelope) -> Result<Envelope> {
        *self.1.lock().unwrap() += 1;
        Err(Arc::clone(&self.0))
    }

    fn class(&self) -> String {
        "MockObject_SenderInterface".to_owned()
    }
}

#[test]
fn testSendingOneByOneStopsAtTheFirstFailure() {
    let failure = transport_exception("Down.");
    let target = Arc::new(FailingTarget(Arc::clone(&failure), Mutex::new(0)));

    let error = outbox_sender(
        Arc::clone(&target) as Sender,
        Arc::new(RecordingBatchSender::new("outbox")),
    )
    .send_batch(batch(vec![
        ("first", message("first", vec![redelivery()])),
        ("new", message("new", vec![])),
        ("second", message("second", vec![redelivery()])),
    ]))
    .expect_err("An exception should have been thrown.");

    assert_eq!(1, *target.1.lock().unwrap());
    let failed = batch_failure(&error);
    let exceptions = failed.get_exceptions();
    assert_eq!([Key::from("first"), Key::from("second")], *keys(exceptions));
    assert!(exceptions.iter().all(|(_, e)| Arc::ptr_eq(&failure, e)));
    assert_eq!([Key::from("new")], *keys(failed.get_envelopes()));
}

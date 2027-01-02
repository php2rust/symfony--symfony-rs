//! Upstream: symfony/messenger Tests/OutboxIntegrationTest.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event_listener::{
    AddErrorDetailsStampListener, ReleaseDeduplicationLockOnFailureListener,
    SendFailedMessageForRetryListener, SendFailedMessageToFailureTransportListener,
    StopWorkerOnMessageLimitListener,
};
use php2rs_rustfony_messenger::exception::{HandlerFailedException, Result, Throwable, thrown};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::middleware::{
    DeduplicateMiddleware, FailedMessageProcessingMiddleware, SendMessageMiddleware,
};
use php2rs_rustfony_messenger::retry::RetryStrategyInterface;
use php2rs_rustfony_messenger::stamp::{
    DeduplicateStamp, DelayStamp, ErrorDetailsStamp, OutboxStamp, RedeliveryStamp,
    SentToFailureTransportStamp, Stamp, stamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::outbox_sender::OutboxSender;
use php2rs_rustfony_messenger::transport::receiver::{
    ListableReceiverInterface as _, ReceiverInterface as _,
};
use php2rs_rustfony_messenger::transport::sender::{
    BatchSenderInterface, KeyedEnvelopes, SenderInterface, SendersLocator,
};
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, SerializerInterface, SigningSerializer,
};
use php2rs_rustfony_messenger::{BatchDispatcher, Envelope, MessageBus, MessageBusInterface as _};
use rstest::rstest;
use symfony_clock::MockClock;
use symfony_event_dispatcher::EventDispatcher;
use symfony_lock::LockFactory;
use symfony_lock::store::InMemoryStore;

use crate::harness::{
    FlakySender, in_memory, retry_strategy, run_worker, subscribe, texts, transport_id,
};
use crate::php_serializer_test::load_fixtures;
use crate::support::{DUMMY_MESSAGE, LateSenders, dummy_message, handle_middleware, senders_map};

/// `OutboxTestBatchSender`.
struct BatchSender {
    outbox: Arc<InMemoryTransport>,
    /// The size of each batch.
    batches: Mutex<Vec<usize>>,
}

impl SenderInterface for BatchSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.outbox.send(envelope)
    }

    fn class(&self) -> String {
        "OutboxTestBatchSender".to_owned()
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }
}

impl BatchSenderInterface for BatchSender {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        self.batches.lock().unwrap().push(envelopes.len());
        envelopes
            .into_iter()
            .map(|(key, envelope)| Ok((key, self.outbox.send(envelope)?)))
            .collect()
    }
}

/// `OutboxTestHandler`.
#[derive(Default)]
struct Handler {
    calls: AtomicUsize,
    should_fail: AtomicBool,
}

impl Handler {
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// `new HandlerDescriptor($handler, ['from_transport' => 'orders'])`.
    fn descriptor(self: &Arc<Self>) -> HandlerDescriptor {
        let handler = Arc::clone(self);
        HandlerDescriptor::new(
            "Symfony\\Component\\Messenger\\Tests\\OutboxTestHandler::__invoke",
            Arc::new(move |_: &[Value]| {
                handler.calls.fetch_add(1, Ordering::SeqCst);
                if handler.should_fail.load(Ordering::SeqCst) {
                    return Err(thrown("RuntimeException", "Handling failed."));
                }
                Ok(Value::Null)
            }),
            php_array!["from_transport" => "orders"],
        )
    }
}

struct Test {
    clock: Arc<MockClock>,
    target: Arc<InMemoryTransport>,
    outbox: Arc<InMemoryTransport>,
    failed: Arc<InMemoryTransport>,
    outbox_sender: Arc<BatchSender>,
    target_sender: Arc<FlakySender>,
    handler: Arc<Handler>,
    bus: Arc<MessageBus>,
    dispatcher: Arc<EventDispatcher>,
}

/// A map of the same transport for each name.
fn failure_senders(failed: &Arc<InMemoryTransport>) -> Arc<ServiceMap<dyn SenderInterface>> {
    let mut senders = ServiceMap::<dyn SenderInterface>::default();
    for name in ["orders", "outbox"] {
        senders.set(name, Arc::clone(failed) as Arc<dyn SenderInterface>);
    }
    Arc::new(senders)
}

impl Test {
    /// `setUp()`.
    fn new() -> Self {
        let clock = Arc::new(MockClock::new("now", None).unwrap());
        let target = in_memory(None, Some(&clock));
        let outbox = in_memory(None, Some(&clock));
        let failed = in_memory(None, Some(&clock));
        let target_sender =
            FlakySender::new(Arc::clone(&target) as _, 0, "The target is unreachable.");
        let outbox_sender = Arc::new(BatchSender {
            outbox: Arc::clone(&outbox),
            batches: Mutex::default(),
        });
        let handler = Arc::new(Handler::default());

        let orders = OutboxSender::new(
            Arc::clone(&target_sender) as _,
            Arc::clone(&outbox_sender) as _,
            "orders",
            "outbox",
            Some("failed".to_owned()),
        );
        let senders = Arc::new(LateSenders::default());
        senders.set("orders", Arc::new(orders));
        senders.set("outbox", Arc::clone(&outbox) as _);
        senders.set("failed", Arc::clone(&failed) as _);

        let mut retry_strategies = ServiceMap::<dyn RetryStrategyInterface>::default();
        for name in ["orders", "outbox"] {
            retry_strategies.set(
                name,
                retry_strategy(1, 1000) as Arc<dyn RetryStrategyInterface>,
            );
        }

        let dispatcher = Arc::new(EventDispatcher::new());
        subscribe(&dispatcher, AddErrorDetailsStampListener);
        subscribe(
            &dispatcher,
            SendFailedMessageForRetryListener::new(
                Arc::clone(&senders) as _,
                Arc::new(retry_strategies),
            ),
        );
        subscribe(
            &dispatcher,
            SendFailedMessageToFailureTransportListener::new(
                failure_senders(&failed),
                None,
                vec![],
            ),
        );
        let lock_factory = LockFactory::new(Arc::new(InMemoryStore::new()));
        subscribe(
            &dispatcher,
            ReleaseDeduplicationLockOnFailureListener::new(lock_factory.clone()),
        );
        subscribe(
            &dispatcher,
            StopWorkerOnMessageLimitListener::new(1, None).unwrap(),
        );

        Self {
            bus: create_bus(&senders, &handler, Some(lock_factory)),
            clock,
            target,
            outbox,
            failed,
            outbox_sender,
            target_sender,
            handler,
            dispatcher,
        }
    }

    fn dispatch(&self, stamps: Vec<Stamp>) {
        self.bus.dispatch(dummy_message("Hey"), stamps).unwrap();
    }

    fn run_worker(&self, name: &str, receiver: &Arc<InMemoryTransport>) -> Option<Throwable> {
        run_worker(
            name,
            Arc::clone(receiver) as _,
            Arc::clone(&self.bus) as _,
            &self.dispatcher,
            Some(&self.clock),
        )
    }

    /// `assertNull($this->runWorker(...))`.
    #[track_caller]
    fn assert_worker_succeeds(&self, name: &str, receiver: &Arc<InMemoryTransport>) {
        let throwable = self.run_worker(name, receiver);
        assert!(throwable.is_none(), "{throwable:?}");
    }

    /// `assertInstanceOf($class, $this->runWorker(...))`.
    #[track_caller]
    fn assert_worker_fails(&self, class: &str, name: &str, receiver: &Arc<InMemoryTransport>) {
        let throwable = self.run_worker(name, receiver);
        assert_eq!(Some(class.to_owned()), throwable.map(|e| e.class()));
    }
}

fn create_bus(
    senders: &Arc<LateSenders>,
    handler: &Arc<Handler>,
    lock_factory: Option<LockFactory>,
) -> Arc<MessageBus> {
    let locator = SendersLocator::new(
        senders_map(&[(DUMMY_MESSAGE, &["orders"])]),
        Arc::clone(senders) as _,
    );
    let send = SendMessageMiddleware::new(Arc::new(locator), None, true);
    let handle = handle_middleware(vec![(DUMMY_MESSAGE, vec![handler.descriptor()])]);
    let bus = if let Some(lock_factory) = lock_factory {
        let failed = FailedMessageProcessingMiddleware::new(None);
        let deduplicate = DeduplicateMiddleware::new(lock_factory);
        MessageBus::new(vec![
            Arc::new(failed),
            Arc::new(deduplicate),
            Arc::new(send),
            handle,
        ])
    } else {
        MessageBus::new(vec![Arc::new(send), handle])
    };
    Arc::new(bus)
}

/// `$transport->get()`.
fn get(transport: &Arc<InMemoryTransport>) -> Vec<Envelope> {
    transport.get(None).unwrap()
}

/// `$envelope->last(OutboxStamp::class)?->getTransportName()`.
fn outbox_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<OutboxStamp>(OutboxStamp::CLASS)
        .map(|stamp| stamp.get_transport_name().to_owned())
}

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

#[test]
fn testMessagesAreStoredInTheOutboxThenForwardedToTheTarget() {
    let test = Test::new();
    // make the message ids of the outbox differ from the ones of the target
    let warm_up = Envelope::new(dummy_message("warm-up"), vec![]);
    let warm_up = test.outbox.send(warm_up).unwrap();
    test.outbox.reject(&warm_up).unwrap();

    test.dispatch(vec![]);

    let stored = get(&test.outbox);
    assert_eq!(1, stored.len());
    assert_eq!(Some("orders"), outbox_name(&stored[0]).as_deref());
    assert_eq!(0, get(&test.target).len());
    assert_eq!(0, test.handler.calls());

    test.assert_worker_succeeds("outbox", &test.outbox);

    // the outbox acknowledged the forwarded message
    assert_eq!(0, get(&test.outbox).len());
    let forwarded = get(&test.target);
    assert_eq!(1, forwarded.len());
    assert_eq!(None, outbox_name(&forwarded[0]));
    // the relay does not handle the message
    assert_eq!(0, test.handler.calls());

    test.assert_worker_succeeds("orders", &test.target);

    assert_eq!(1, test.handler.calls());
    assert_eq!(0, get(&test.target).len());
}

impl Test {
    fn dispatch_once(&self, only_deduplicate_in_queue: bool) {
        self.dispatch(vec![stamp(DeduplicateStamp::with_options(
            "key",
            Some(300.0),
            only_deduplicate_in_queue,
        ))]);
    }

    /// `count($this->outbox->getSent())`.
    fn stored(&self) -> usize {
        self.outbox.get_sent().unwrap().len()
    }
}

#[rstest]
#[case(true)]
#[case(false)]
fn testMessagesStayDeduplicatedOnceForwardedToTheTarget(#[case] only_in_queue: bool) {
    let test = Test::new();

    test.dispatch_once(only_in_queue);
    test.dispatch_once(only_in_queue);
    assert_eq!(1, test.stored());

    test.assert_worker_succeeds("outbox", &test.outbox);
    test.dispatch_once(only_in_queue);
    assert_eq!(
        1,
        test.stored(),
        "the forwarded message is still in the target transport"
    );

    test.assert_worker_succeeds("orders", &test.target);
    test.dispatch_once(only_in_queue);
    assert_eq!(2, test.stored());
}

#[rstest]
#[case(true)]
#[case(false)]
fn testMessagesAreNotDeduplicatedAnymoreOnceTheOutboxFailedToForwardThem(
    #[case] only_in_queue: bool,
) {
    let test = Test::new();
    *test.target_sender.failures.lock().unwrap() = 2;

    test.dispatch_once(only_in_queue);
    test.assert_worker_fails(TRANSPORT_EXCEPTION, "outbox", &test.outbox);
    test.clock.sleep(2.0).unwrap();
    test.assert_worker_fails(TRANSPORT_EXCEPTION, "outbox", &test.outbox);
    assert_eq!(1, test.failed.get_sent().unwrap().len());

    let stored = test.stored();
    test.dispatch_once(only_in_queue);
    assert_eq!(1 + stored, test.stored());
}

#[test]
fn testABatchIsStoredInTheOutboxWithOneRequestThenForwardedToTheTarget() {
    let test = Test::new();

    let envelopes = BatchDispatcher::new(Arc::clone(&test.bus) as _)
        .dispatch(["a", "b", "c"].map(dummy_message), &[])
        .unwrap();

    assert_eq!(vec![3], *test.outbox_sender.batches.lock().unwrap());
    let ids: Vec<_> = envelopes.iter().filter_map(transport_id).collect();
    assert_eq!(vec![Value::Int(1), Value::Int(2), Value::Int(3)], ids);
    assert_eq!(None, outbox_name(&envelopes[0]));
    let stored = test.outbox.all(None).unwrap();
    assert_eq!(3, stored.len());
    assert_eq!(Some("orders"), outbox_name(&stored[2]).as_deref());
    assert_eq!(0, test.target.all(None).unwrap().len());

    for _ in 0..3 {
        test.assert_worker_succeeds("outbox", &test.outbox);
    }

    assert_eq!(0, test.outbox.all(None).unwrap().len());
    assert_eq!(vec!["a", "b", "c"], texts(&test.target.all(None).unwrap()));
    assert_eq!(0, test.handler.calls());
}

#[test]
fn testTheDelayIsAppliedByTheOutboxOnly() {
    let test = Test::new();
    test.dispatch(vec![stamp(DelayStamp::new(5000))]);

    assert_eq!(0, get(&test.outbox).len());

    test.clock.sleep(6.0).unwrap();
    assert_eq!(1, get(&test.outbox).len());
    test.assert_worker_succeeds("outbox", &test.outbox);

    // the target delivers the message without delaying it again
    let forwarded = get(&test.target);
    assert_eq!(1, forwarded.len());
    assert!(forwarded[0].last(DelayStamp::CLASS).is_none());
}

#[test]
fn testARelayFailureIsRetriedThenSentToTheFailureTransportThenRetriedFromThere() {
    let test = Test::new();
    *test.target_sender.failures.lock().unwrap() = 2;
    test.dispatch(vec![]);

    test.assert_worker_fails(TRANSPORT_EXCEPTION, "outbox", &test.outbox);
    assert_eq!(0, get(&test.target).len());
    assert_eq!(0, get(&test.failed).len());

    test.clock.sleep(2.0).unwrap();
    // the retry strategy of the outbox applies to the relay
    let retried = get(&test.outbox);
    assert_eq!(1, retried.len());
    assert_eq!(
        1,
        RedeliveryStamp::get_retry_count_from_envelope(&retried[0])
    );

    test.assert_worker_fails(TRANSPORT_EXCEPTION, "outbox", &test.outbox);
    assert_eq!(0, get(&test.outbox).len());
    assert_eq!(0, get(&test.target).len());

    test.clock.sleep(1.0).unwrap();
    // the failure transport of the outbox receives the message
    let failed = get(&test.failed);
    assert_eq!(1, failed.len());
    let sent = failed[0]
        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        .unwrap();
    assert_eq!("outbox", sent.get_original_receiver_name());
    assert_eq!(Some("orders"), outbox_name(&failed[0]).as_deref());

    // messenger:failed:retry consumes the failure transport: the message re-enters the relay
    test.assert_worker_succeeds("failed", &test.failed);

    assert_eq!(0, get(&test.failed).len());
    assert_eq!(0, get(&test.outbox).len());
    let forwarded = get(&test.target);
    assert_eq!(1, forwarded.len());
    for class in [
        OutboxStamp::CLASS,
        RedeliveryStamp::CLASS,
        SentToFailureTransportStamp::CLASS,
        ErrorDetailsStamp::CLASS,
        DelayStamp::CLASS,
    ] {
        let stamp = forwarded[0].last(class);
        assert!(stamp.is_none(), "{class} must not reach the target");
    }

    test.assert_worker_succeeds("orders", &test.target);
    assert_eq!(1, test.handler.calls());
}

#[test]
fn testARetryFromTheTargetDoesNotGoThroughTheOutbox() {
    let test = Test::new();
    test.handler.should_fail.store(true, Ordering::SeqCst);
    test.dispatch(vec![]);

    test.assert_worker_succeeds("outbox", &test.outbox);
    test.assert_worker_fails(HandlerFailedException::CLASS, "orders", &test.target);

    assert_eq!(1, test.handler.calls());
    // the retry is sent to the target directly
    assert_eq!(1, test.outbox.get_sent().unwrap().len());

    test.clock.sleep(2.0).unwrap();
    let retried = get(&test.target);
    assert_eq!(1, retried.len());
    assert_eq!(
        1,
        RedeliveryStamp::get_retry_count_from_envelope(&retried[0])
    );
    assert_eq!(None, outbox_name(&retried[0]));

    test.handler.should_fail.store(false, Ordering::SeqCst);
    test.assert_worker_succeeds("orders", &test.target);
    assert_eq!(2, test.handler.calls());
    assert_eq!(0, get(&test.target).len());
}

/// `new SigningSerializer(new PhpSerializer(), 'signing-key')`.
fn signing() -> Arc<dyn SerializerInterface> {
    let php_serializer = Arc::new(PhpSerializer::new());
    Arc::new(SigningSerializer::new(php_serializer, "signing-key", None, false).unwrap())
}

/// The same with the message types to sign, which is deprecated.
fn signing_types(class: &str) -> Arc<dyn SerializerInterface> {
    let types = vec![class.to_owned()];
    let (serializer, deprecations) = symfony_deprecation_contracts::collect(|| {
        let php_serializer = Arc::new(PhpSerializer::new());
        SigningSerializer::with_signed_message_types(php_serializer, "signing-key", types, None)
    });
    assert_eq!(1, deprecations.len());
    Arc::new(serializer.unwrap())
}

#[rstest]
#[case::outbox_signing_every_message(signing(), true)]
#[case::outbox_not_signing(Arc::new(PhpSerializer::new()) as Arc<dyn SerializerInterface>, false)]
fn testATargetThatSignsEveryMessageAcceptsOnlyWhatItsOutboxVerified(
    #[case] outbox_serializer: Arc<dyn SerializerInterface>,
    #[case] expect_accepted: bool,
) {
    assert_accepts_only_what_its_outbox_verified(outbox_serializer, expect_accepted);
}

#[rstest]
#[case::outbox_signing_the_message_type(DUMMY_MESSAGE, true)]
#[case::outbox_signing_other_message_types("stdClass", false)]
fn testATargetThatSignsEveryMessageAcceptsOnlyWhatItsOutboxThatSignsMessageTypesVerified(
    #[case] signed_type: &str,
    #[case] expect_accepted: bool,
) {
    assert_accepts_only_what_its_outbox_verified(signing_types(signed_type), expect_accepted);
}

fn assert_accepts_only_what_its_outbox_verified(
    outbox_serializer: Arc<dyn SerializerInterface>,
    expect_accepted: bool,
) {
    load_fixtures();
    let mut test = Test::new();
    test.target = in_memory(Some(signing()), Some(&test.clock));
    test.outbox = in_memory(Some(outbox_serializer), Some(&test.clock));
    let orders = OutboxSender::new(
        Arc::clone(&test.target) as _,
        Arc::clone(&test.outbox) as _,
        "orders",
        "outbox",
        None,
    );
    let senders = Arc::new(LateSenders::default());
    senders.set("orders", Arc::new(orders));
    senders.set("outbox", Arc::clone(&test.outbox) as _);
    test.bus = create_bus(&senders, &test.handler, None);

    test.dispatch(vec![]);
    test.assert_worker_succeeds("outbox", &test.outbox);

    let forwarded = get(&test.target);
    assert_eq!(1, forwarded.len());
    let expected = if expect_accepted {
        DUMMY_MESSAGE
    } else {
        "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException"
    };
    assert_eq!(expected, forwarded[0].message_class());
}

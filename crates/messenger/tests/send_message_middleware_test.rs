//! Upstream: symfony/messenger Tests/Middleware/SendMessageMiddlewareTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::{
    MessageSentToTransportsEvent, SendMessageToTransportsEvent,
};
use php2rs_rustfony_messenger::exception::ExceptionClass;
use php2rs_rustfony_messenger::middleware::{MiddlewareInterface, SendMessageMiddleware};
use php2rs_rustfony_messenger::stamp::{
    OutboxStamp, ReceivedStamp, RedispatchStamp, SentStamp, SentToFailureTransportStamp, Stamp,
    TransportNamesStamp, TrustStamp, stamp,
};
use php2rs_rustfony_messenger::transport::outbox_sender::OutboxSender;
use php2rs_rustfony_messenger::transport::sender::{Sender, SenderInterface, SendersLocator};
use rstest::rstest;
use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface, EventObject, Throwable as DispatcherError,
};

use crate::support::{
    DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE, MockSender, child_dummy_message, dummy_message,
    envelope_lists_equal, envelopes_equal, get_stack_mock,
};

/// `createSendersLocator($sendersMap, $senders)`.
fn create_senders_locator(
    senders_map: &[(&str, &[&str])],
    senders: &[(&str, Arc<MockSender>)],
) -> Arc<SendersLocator> {
    let mut container = ServiceMap::<dyn SenderInterface>::default();
    for (id, sender) in senders {
        container.set(*id, Arc::clone(sender) as Sender);
    }
    Arc::new(SendersLocator::new(
        senders_map
            .iter()
            .map(|(class, aliases)| {
                (
                    (*class).to_owned(),
                    aliases.iter().map(|&a| a.to_owned()).collect(),
                )
            })
            .collect(),
        Arc::new(container),
    ))
}

fn sent_stamp(alias: &str) -> SentStamp {
    SentStamp::new(MockSender::CLASS, Some(alias.to_owned()))
}

/// What a dispatched event held: its class, envelope and sender aliases.
type Recorded = (&'static str, Envelope, Vec<String>);

/// `createMock(EventDispatcherInterface::class)`, recording the events.
#[derive(Default)]
struct RecordingDispatcher {
    events: Mutex<Vec<Recorded>>,
}

impl EventDispatcherInterface for RecordingDispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> Result<(), DispatcherError> {
        let class = event.class();
        let (envelope, senders) =
            if let Some(event) = event.downcast_ref::<SendMessageToTransportsEvent>() {
                (event.get_envelope().clone(), event.get_senders().clone())
            } else if let Some(event) = event.downcast_ref::<MessageSentToTransportsEvent>() {
                (event.get_envelope().clone(), event.get_senders().clone())
            } else {
                panic!("unexpected event {class}");
            };
        let aliases = senders.into_iter().map(|(alias, _)| alias).collect();
        self.events.lock().unwrap().push((class, envelope, aliases));
        Ok(())
    }
}

fn assert_events(expected: &[(&str, &Envelope, &[&str])], dispatcher: &RecordingDispatcher) {
    let events = dispatcher.events.lock().unwrap();
    assert_eq!(expected.len(), events.len());
    for ((class, envelope, aliases), (actual_class, actual_envelope, actual_aliases)) in
        expected.iter().zip(events.iter())
    {
        assert_eq!(class, actual_class);
        assert!(envelopes_equal(envelope, actual_envelope));
        assert_eq!(*aliases, actual_aliases.as_slice());
    }
}

#[test]
fn testItSendsTheMessageToAssignedSender() {
    let envelope = Envelope::new(dummy_message("Hey"), vec![]);
    let sender = Arc::new(MockSender::default());
    let senders_locator = create_senders_locator(
        &[(DUMMY_MESSAGE, &["my_sender"])],
        &[("my_sender", Arc::clone(&sender))],
    );
    let middleware = SendMessageMiddleware::new(senders_locator, None, true);

    let (stack, _) = get_stack_mock(false);
    let returned = middleware.handle(envelope.clone(), &*stack).unwrap();

    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert!(envelopes_equal(
        &envelope.with_stamp(sent_stamp("my_sender")),
        &sent[0]
    ));
    let stamp = returned
        .last_of::<SentStamp>(SentStamp::CLASS)
        .expect("it adds a sent stamp");
    assert_eq!(&Some("my_sender".to_owned()), stamp.get_sender_alias());
    assert_eq!(MockSender::CLASS, stamp.get_sender_class());
}

#[test]
fn testItSendsTheMessageToMultipleSenders() {
    let envelope = Envelope::new(dummy_message("Hey"), vec![]);
    let (sender, sender2) = (
        Arc::new(MockSender::default()),
        Arc::new(MockSender::default()),
    );
    let senders_locator = create_senders_locator(
        &[(DUMMY_MESSAGE, &["foo", "bar"])],
        &[("foo", Arc::clone(&sender)), ("bar", Arc::clone(&sender2))],
    );
    let middleware = SendMessageMiddleware::new(senders_locator, None, true);

    let (stack, _) = get_stack_mock(false);
    let envelope = middleware.handle(envelope, &*stack).unwrap();

    let last_alias = |envelope: &Envelope| {
        envelope
            .last_of::<SentStamp>(SentStamp::CLASS)
            .and_then(|stamp| stamp.get_sender_alias().clone())
    };
    // last SentStamp should be the "foo" alias
    assert_eq!(Some("foo".to_owned()), last_alias(&sender.sent()[0]));
    // last SentStamp should be the "bar" alias
    assert_eq!(Some("bar".to_owned()), last_alias(&sender2.sent()[0]));
    assert_eq!(2, envelope.all_of(SentStamp::CLASS).len());
}

/// The three tests where the locator matches by a parent class, an
/// interface or a wildcard.
fn assert_sent_once(
    message: php2rs_compatibility_tools::value::Object,
    senders_map: &[(&str, &[&str])],
) {
    let envelope = Envelope::new(message, vec![]);
    let sender = Arc::new(MockSender::default());
    let senders_locator =
        create_senders_locator(senders_map, &[("foo_sender", Arc::clone(&sender))]);
    let middleware = SendMessageMiddleware::new(senders_locator, None, true);
    let (stack, _) = get_stack_mock(false);
    middleware.handle(envelope.clone(), &*stack).unwrap();
    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert!(envelopes_equal(
        &envelope.with_stamp(sent_stamp("foo_sender")),
        &sent[0]
    ));
}

#[test]
fn testItSendsTheMessageToAssignedSenderWithPreWrappedMessage() {
    assert_sent_once(
        child_dummy_message("Hey"),
        &[(DUMMY_MESSAGE, &["foo_sender"])],
    );
}

#[test]
fn testItSendsTheMessageBasedOnTheMessageParentClass() {
    assert_sent_once(
        child_dummy_message("Hey"),
        &[(DUMMY_MESSAGE, &["foo_sender"])],
    );
}

#[test]
fn testItSendsTheMessageBasedOnTheMessageInterface() {
    assert_sent_once(
        dummy_message("Hey"),
        &[(DUMMY_MESSAGE_INTERFACE, &["foo_sender"])],
    );
}

#[test]
fn testItSendsTheMessageBasedOnWildcard() {
    assert_sent_once(dummy_message("Hey"), &[("*", &["foo_sender"])]);
}

#[test]
fn testItCallsTheNextMiddlewareWhenNoSenderForThisMessage() {
    let envelope = Envelope::new(dummy_message("Hey"), vec![]);
    let middleware = SendMessageMiddleware::new(create_senders_locator(&[], &[]), None, true);
    let (stack, next) = get_stack_mock(true);
    middleware.handle(envelope, &*stack).unwrap();
    assert_eq!(1, next.unwrap().calls.load(Ordering::SeqCst));
}

#[test]
fn testItSkipsReceivedMessages() {
    let envelope =
        Envelope::new(dummy_message("Hey"), vec![]).with([stamp(ReceivedStamp::new("transport"))]);
    let sender = Arc::new(MockSender::default());
    let senders_locator =
        create_senders_locator(&[("*", &["foo"])], &[("foo", Arc::clone(&sender))]);
    let middleware = SendMessageMiddleware::new(senders_locator, None, true);

    let (stack, _) = get_stack_mock(true);
    let envelope = middleware.handle(envelope, &*stack).unwrap();
    assert!(sender.sent().is_empty());
    assert!(
        envelope.last(SentStamp::CLASS).is_none(),
        "it does not add sent stamp for received messages"
    );
}

/// A sender that returns a fixed envelope (`willReturn($envelope)`).
struct ReturningSender {
    envelope: Envelope,
    calls: AtomicUsize,
}

impl ReturningSender {
    fn new(envelope: &Envelope) -> Arc<Self> {
        Arc::new(Self {
            envelope: envelope.clone(),
            calls: AtomicUsize::new(0),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl SenderInterface for ReturningSender {
    fn send(&self, _envelope: Envelope) -> php2rs_rustfony_messenger::exception::Result<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.envelope.clone())
    }

    fn class(&self) -> String {
        MockSender::CLASS.to_owned()
    }
}

/// A `SendersLocator` over returning senders.
fn returning_locator(
    aliases: &[&str],
    senders: &[(&str, &Arc<ReturningSender>)],
) -> Arc<SendersLocator> {
    let mut container = ServiceMap::<dyn SenderInterface>::default();
    for (id, sender) in senders {
        container.set(*id, Arc::clone(sender) as Sender);
    }
    Arc::new(SendersLocator::new(
        vec![(
            DUMMY_MESSAGE.to_owned(),
            aliases.iter().map(|&a| a.to_owned()).collect(),
        )],
        Arc::new(container),
    ))
}

/// `$envelope->withoutAll($removed)->with(new SentStamp($class, $alias))`.
fn sent_without(envelope: &Envelope, removed: &str, class: &str, alias: &str) -> Envelope {
    envelope
        .without_all(removed)
        .with_stamp(SentStamp::new(class, Some(alias.to_owned())))
}

/// The locator of `senders`, with these senders for `DummyMessage`.
fn locator_of(routed: &[&str], senders: Vec<(&str, Sender)>) -> Arc<SendersLocator> {
    let mut container = ServiceMap::<dyn SenderInterface>::default();
    for (id, sender) in senders {
        container.set(id, sender);
    }
    let aliases = routed.iter().map(|&alias| alias.to_owned()).collect();
    Arc::new(SendersLocator::new(
        vec![(DUMMY_MESSAGE.to_owned(), aliases)],
        Arc::new(container),
    ))
}

fn received(transport: &str) -> Stamp {
    stamp(ReceivedStamp::new(transport))
}

/// A message received from `transport` with `new OutboxStamp('orders')`.
fn from_outbox(transport: &str) -> Envelope {
    let stamps = vec![
        received(transport),
        stamp(OutboxStamp::new("orders", PhpArray::new())),
    ];
    Envelope::new(dummy_message("Hey"), stamps)
}

/// `new OutboxSender($target, $outbox, 'orders', 'outbox',
/// $failureTransportName)`.
fn outbox_sender(target: &Arc<MockSender>, outbox: &Arc<MockSender>, failed: bool) -> Sender {
    Arc::new(OutboxSender::new(
        Arc::clone(target) as Sender,
        Arc::clone(outbox) as Sender,
        "orders",
        "outbox",
        failed.then(|| "failed".to_owned()),
    ))
}

/// The result of the middleware, with `getStackMock($nextIsCalled)`.
fn handle(
    middleware: &SendMessageMiddleware,
    envelope: Envelope,
    next_is_called: bool,
) -> Envelope {
    let (stack, next) = get_stack_mock(next_is_called);
    let envelope = middleware.handle(envelope, &*stack).unwrap();
    if let Some(next) = next {
        assert_eq!(1, next.calls.load(Ordering::SeqCst));
    }
    envelope
}

fn sender_alias(envelope: &Envelope) -> Option<String> {
    let stamp = envelope.last_of::<SentStamp>(SentStamp::CLASS)?;
    stamp.get_sender_alias().clone()
}

#[test]
fn testItForwardsAReceivedMessageCarryingAnOutboxStamp() {
    let envelope = from_outbox("outbox");
    let (target, routed) = (Arc::default(), Arc::<MockSender>::default());
    let locator = locator_of(
        &["routed"],
        vec![
            ("orders", outbox_sender(&target, &Arc::default(), false)),
            ("routed", Arc::clone(&routed) as Sender),
        ],
    );
    let middleware = SendMessageMiddleware::new(locator, None, true);

    let handled = handle(&middleware, envelope.clone(), false);

    let expected = sent_without(&envelope, OutboxStamp::CLASS, OutboxSender::CLASS, "orders");
    assert!(envelope_lists_equal(&[expected], &target.sent()));
    assert_eq!(0, routed.sent().len());
    assert_eq!(Some("orders"), sender_alias(&handled).as_deref());
}

#[test]
fn testItDispatchesTheEventsWhenForwardingFromTheOutbox() {
    let envelope = from_outbox("outbox");
    let target = Arc::default();
    let sender = outbox_sender(&target, &Arc::default(), false);
    let dispatcher = Arc::new(RecordingDispatcher::default());
    let middleware = SendMessageMiddleware::new(
        locator_of(&[], vec![("orders", sender)]),
        Some(Arc::clone(&dispatcher) as Arc<dyn EventDispatcherInterface>),
        true,
    );

    handle(&middleware, envelope.clone(), false);

    assert_eq!(1, target.sent().len());
    let sent = sent_without(&envelope, OutboxStamp::CLASS, OutboxSender::CLASS, "orders");
    assert_events(
        &[
            (SendMessageToTransportsEvent::CLASS, &envelope, &["orders"]),
            (MessageSentToTransportsEvent::CLASS, &sent, &["orders"]),
        ],
        &dispatcher,
    );
}

/// A listener of `SendMessageToTransportsEvent` that removes the
/// `OutboxStamp`.
struct OutboxStampRemover;

impl EventDispatcherInterface for OutboxStampRemover {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> Result<(), DispatcherError> {
        if let Some(event) = event.downcast_mut::<SendMessageToTransportsEvent>() {
            let envelope = event.get_envelope().without_all(OutboxStamp::CLASS);
            event.set_envelope(envelope);
        }
        Ok(())
    }
}

#[test]
fn testTheOutboxStampIsRestoredWhenAListenerRemovesIt() {
    let (target, outbox) = (Arc::default(), Arc::default());
    let sender = outbox_sender(&target, &outbox, false);
    let middleware = SendMessageMiddleware::new(
        locator_of(&[], vec![("orders", sender)]),
        Some(Arc::new(OutboxStampRemover)),
        true,
    );

    handle(&middleware, from_outbox("outbox"), false);

    assert_eq!((1, 0), (target.sent().len(), outbox.sent().len()));
}

#[test]
fn testItHandlesAMessageWithAnOutboxStampReceivedFromAnotherTransportThanTheOutbox() {
    let target = Arc::default();
    let sender = outbox_sender(&target, &Arc::default(), false);
    let locator = locator_of(&[], vec![("orders", sender)]);
    let middleware = SendMessageMiddleware::new(locator, None, true);

    let envelope = handle(&middleware, from_outbox("external"), true);

    assert_eq!(0, target.sent().len());
    assert!(envelope.last(SentStamp::CLASS).is_none());
}

/// The message is handled: `orders` is a sender without outbox.
fn assert_handled_with_plain_sender(envelope: Envelope) {
    let target = Arc::<MockSender>::default();
    let locator = locator_of(&[], vec![("orders", Arc::clone(&target) as Sender)]);
    let middleware = SendMessageMiddleware::new(locator, None, true);

    let envelope = handle(&middleware, envelope, true);

    assert_eq!(0, target.sent().len());
    assert!(envelope.last(SentStamp::CLASS).is_none());
}

#[test]
fn testItHandlesAMessageWithAnOutboxStampNamingATransportWithoutOutbox() {
    assert_handled_with_plain_sender(from_outbox("outbox"));
}

#[rstest]
#[case::failed_in_the_outbox(Some("outbox"), true)]
#[case::failed_elsewhere(Some("external"), false)]
#[case::never_failed(None, false)]
fn testItForwardsFromTheFailureTransportOfTheOutboxWhatTheOutboxFailedToForward(
    #[case] original_receiver_name: Option<&str>,
    #[case] forwarded: bool,
) {
    let envelope = from_outbox("failed")
        .with(original_receiver_name.map(|name| stamp(SentToFailureTransportStamp::new(name))));
    let target = Arc::default();
    let sender = outbox_sender(&target, &Arc::default(), true);
    let locator = locator_of(&[], vec![("orders", sender)]);
    let middleware = SendMessageMiddleware::new(locator, None, true);

    handle(&middleware, envelope, !forwarded);

    assert_eq!(usize::from(forwarded), target.sent().len());
}

#[test]
fn testItHandlesAMessageReceivedFromTheTargetOfItsOutboxStamp() {
    assert_handled_with_plain_sender(from_outbox("orders"));
}

/// A trusted message received from `scheduler_default`, with a
/// `RedispatchStamp`.
fn redispatched() -> Envelope {
    let stamps = vec![
        received("scheduler_default"),
        stamp(TrustStamp::trusted()),
        stamp(RedispatchStamp::new()),
    ];
    Envelope::new(dummy_message("Hey"), stamps)
}

#[test]
fn testItSendsAReceivedMessageCarryingARedispatchStampToItsTransports() {
    let envelope = redispatched().with_stamp(TransportNamesStamp::new(vec!["orders".to_owned()]));
    let (target, routed) = (Arc::<MockSender>::default(), Arc::<MockSender>::default());
    let locator = locator_of(
        &["routed"],
        vec![
            ("orders", Arc::clone(&target) as Sender),
            ("routed", Arc::clone(&routed) as Sender),
        ],
    );
    let middleware = SendMessageMiddleware::new(locator, None, true);

    let handled = handle(&middleware, envelope.clone(), false);

    let expected = sent_without(
        &envelope,
        RedispatchStamp::CLASS,
        MockSender::CLASS,
        "orders",
    );
    assert!(envelope_lists_equal(&[expected], &target.sent()));
    assert_eq!(0, routed.sent().len());
    assert_eq!(Some("orders"), sender_alias(&handled).as_deref());
    assert!(handled.last(RedispatchStamp::CLASS).is_none());
}

/// The middleware that sends `DummyMessage` to `routed`.
fn routed_middleware(routed: &Arc<MockSender>) -> SendMessageMiddleware {
    let routed = Arc::clone(routed) as Sender;
    SendMessageMiddleware::new(
        locator_of(&["routed"], vec![("routed", routed)]),
        None,
        true,
    )
}

#[test]
fn testItSendsAReceivedMessageCarryingARedispatchStampToItsConfiguredSenders() {
    let envelope = redispatched();
    let routed = Arc::default();

    handle(&routed_middleware(&routed), envelope.clone(), false);

    let expected = sent_without(
        &envelope,
        RedispatchStamp::CLASS,
        MockSender::CLASS,
        "routed",
    );
    assert!(envelope_lists_equal(&[expected], &routed.sent()));
}

#[test]
fn testItHandlesAReceivedMessageCarryingARedispatchStampWhenItHasNoSender() {
    let middleware = SendMessageMiddleware::new(create_senders_locator(&[], &[]), None, true);

    let envelope = handle(&middleware, redispatched(), true);

    assert!(envelope.last(SentStamp::CLASS).is_none());
}

#[rstest]
#[case::without_trust_stamp(None)]
#[case::untrusted(Some(stamp(TrustStamp::untrusted())))]
// what `unserialize()` gives
#[case::with_a_trust_stamp_that_this_process_did_not_create(
    Some(stamp(TrustStamp::from_properties(&PhpArray::new()).unwrap()))
)]
fn testItHandlesAReceivedMessageCarryingARedispatchStampWhenItIsNotTrusted(
    #[case] trust: Option<Stamp>,
) {
    let mut stamps = vec![received("async")];
    stamps.extend(trust);
    stamps.push(stamp(RedispatchStamp::new()));
    let routed = Arc::default();

    handle(
        &routed_middleware(&routed),
        Envelope::new(dummy_message("Hey"), stamps),
        true,
    );

    assert_eq!(0, routed.sent().len());
}

#[test]
fn testItDispatchesTheEventOneTime() {
    let envelope = Envelope::new(dummy_message("original envelope"), vec![]);
    let (sender1, sender2) = (
        ReturningSender::new(&envelope),
        ReturningSender::new(&envelope),
    );
    let dispatcher = Arc::new(RecordingDispatcher::default());
    let senders_locator =
        returning_locator(&["foo", "bar"], &[("foo", &sender1), ("bar", &sender2)]);
    let middleware = SendMessageMiddleware::new(senders_locator, Some(dispatcher.clone()), true);

    let (stack, _) = get_stack_mock(false);
    middleware.handle(envelope.clone(), &*stack).unwrap();

    assert_events(
        &[
            (
                SendMessageToTransportsEvent::CLASS,
                &envelope,
                &["foo", "bar"],
            ),
            (
                MessageSentToTransportsEvent::CLASS,
                &envelope,
                &["foo", "bar"],
            ),
        ],
        &dispatcher,
    );
    assert_eq!(1, sender1.calls());
    assert_eq!(1, sender2.calls());
}

#[test]
fn testItDoesNotDispatchWithNoSenders() {
    let envelope = Envelope::new(dummy_message("original envelope"), vec![]);
    let dispatcher = Arc::new(RecordingDispatcher::default());
    let middleware = SendMessageMiddleware::new(
        create_senders_locator(&[], &[]),
        Some(dispatcher.clone()),
        true,
    );
    let (stack, _) = get_stack_mock(true);
    middleware.handle(envelope, &*stack).unwrap();
    assert!(dispatcher.events.lock().unwrap().is_empty());
}

#[test]
fn testThrowsNoRoutingException() {
    let envelope = Envelope::new(dummy_message("original envelope"), vec![]);
    let senders_locator = create_senders_locator(&[(DUMMY_MESSAGE, &[])], &[]);
    // `new EventDispatcher()` without listeners.
    let middleware = SendMessageMiddleware::new(
        senders_locator,
        Some(Arc::new(RecordingDispatcher::default())),
        false,
    );
    let (stack, _) = get_stack_mock(false);
    let error = middleware.handle(envelope, &*stack).unwrap_err();
    assert!(error.is_a(&ExceptionClass::NoSenderForMessage.class()));
    assert!(error.message().to_string_lossy().contains(
        "No sender for message \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage\""
    ));
}

#[test]
fn testAllowNoRouting() {
    let envelope = Envelope::new(dummy_message("original envelope"), vec![]);
    let sender = ReturningSender::new(&envelope);
    let dispatcher = Arc::new(RecordingDispatcher::default());
    let senders_locator = returning_locator(&["foo"], &[("foo", &sender)]);
    let middleware = SendMessageMiddleware::new(senders_locator, Some(dispatcher.clone()), true);

    let (stack, _) = get_stack_mock(false);
    middleware.handle(envelope.clone(), &*stack).unwrap();

    assert_events(
        &[
            (SendMessageToTransportsEvent::CLASS, &envelope, &["foo"]),
            (MessageSentToTransportsEvent::CLASS, &envelope, &["foo"]),
        ],
        &dispatcher,
    );
    assert_eq!(1, sender.calls());
}

//! Upstream: symfony/messenger Tests/Middleware/SendMessageMiddlewareTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface, EventObject, Throwable as DispatcherError,
};
use symfony_messenger::Envelope;
use symfony_messenger::container::ServiceMap;
use symfony_messenger::event::{MessageSentToTransportsEvent, SendMessageToTransportsEvent};
use symfony_messenger::exception::ExceptionClass;
use symfony_messenger::middleware::{MiddlewareInterface, SendMessageMiddleware};
use symfony_messenger::stamp::{ReceivedStamp, SentStamp, stamp};
use symfony_messenger::transport::sender::{Sender, SenderInterface, SendersLocator};

use crate::support::{
    DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE, MockSender, child_dummy_message, dummy_message,
    envelopes_equal, get_stack_mock,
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
fn assert_sent_once(message: php_value::Object, senders_map: &[(&str, &[&str])]) {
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
    fn send(&self, _envelope: Envelope) -> symfony_messenger::exception::Result<Envelope> {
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

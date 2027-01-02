//! Upstream: symfony/messenger Tests/EventListener/SendFailedMessageForRetryListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::{WorkerMessageFailedEvent, WorkerMessageRetriedEvent};
use php2rs_rustfony_messenger::event_listener::SendFailedMessageForRetryListener;
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Result, Throwable, thrown,
};
use php2rs_rustfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_messenger::stamp::{
    DelayStamp, RedeliveryStamp, SentForRetryStamp, Stamp, TransportMessageIdStamp,
};
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use rstest::rstest;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};

use crate::support::{MockSender, std_class};

/// `createMock(RetryStrategyInterface::class)`: answers and counts the
/// calls, and records the throwables it got.
#[derive(Debug, Default)]
struct MockRetryStrategy {
    retryable: bool,
    waiting_time: i64,
    is_retryable_calls: AtomicUsize,
    get_waiting_time_calls: AtomicUsize,
    arguments: Mutex<Vec<(Envelope, Option<Throwable>)>>,
}

impl MockRetryStrategy {
    fn new(retryable: bool, waiting_time: i64) -> Arc<Self> {
        Arc::new(Self {
            retryable,
            waiting_time,
            ..Self::default()
        })
    }

    fn is_retryable_calls(&self) -> usize {
        self.is_retryable_calls.load(Ordering::SeqCst)
    }

    fn get_waiting_time_calls(&self) -> usize {
        self.get_waiting_time_calls.load(Ordering::SeqCst)
    }
}

impl RetryStrategyInterface for MockRetryStrategy {
    fn is_retryable(&self, message: &Envelope, throwable: Option<&Throwable>) -> bool {
        self.is_retryable_calls.fetch_add(1, Ordering::SeqCst);
        self.arguments
            .lock()
            .unwrap()
            .push((message.clone(), throwable.cloned()));
        self.retryable
    }

    fn get_waiting_time(&self, message: &Envelope, throwable: Option<&Throwable>) -> Result<i64> {
        self.get_waiting_time_calls.fetch_add(1, Ordering::SeqCst);
        self.arguments
            .lock()
            .unwrap()
            .push((message.clone(), throwable.cloned()));
        Ok(self.waiting_time)
    }
}

/// `createMock(EventDispatcherInterface::class)`: records the envelopes
/// of the retried events.
#[derive(Debug, Default)]
struct MockDispatcher {
    retried: Mutex<Vec<Envelope>>,
    dispatches: AtomicUsize,
}

impl EventDispatcherInterface for MockDispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> std::result::Result<(), symfony_event_dispatcher_contracts::Throwable> {
        self.dispatches.fetch_add(1, Ordering::SeqCst);
        if let Some(event) = event.downcast_ref::<WorkerMessageRetriedEvent>() {
            self.retried
                .lock()
                .unwrap()
                .push(event.get_envelope().clone());
        }
        Ok(())
    }
}

/// `$sendersLocator` with the sender as `my_receiver`.
fn senders(sender: &Arc<MockSender>) -> Arc<ServiceMap<dyn SenderInterface>> {
    let mut locator: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    locator.set(
        "my_receiver",
        Arc::clone(sender) as Arc<dyn SenderInterface>,
    );
    Arc::new(locator)
}

/// `$retryStrategyLocator` with the strategy as `my_receiver`.
fn strategies(
    strategy: Arc<dyn RetryStrategyInterface>,
) -> Arc<ServiceMap<dyn RetryStrategyInterface>> {
    let mut locator: ServiceMap<dyn RetryStrategyInterface> = ServiceMap::default();
    locator.set("my_receiver", strategy);
    Arc::new(locator)
}

fn sent_for_retry(event: &WorkerMessageFailedEvent) -> Option<bool> {
    event
        .get_envelope()
        .last_of::<SentForRetryStamp>(SentForRetryStamp::CLASS)
        .map(|stamp| *stamp.is_sent())
}

fn recoverable(retry_delay: Option<i64>, force_retry: bool) -> Throwable {
    MessengerException::new(
        ExceptionClass::RecoverableMessageHandling {
            retry_delay,
            force_retry,
        },
        "retry",
    )
    .into()
}

/// The delay and the retry count of the one envelope sent.
fn sent_delay_and_retry_count(sender: &MockSender) -> (i64, i64) {
    let sent = sender.sent();
    assert_eq!(1, sent.len());
    let delay = sent[0].last_of::<DelayStamp>(DelayStamp::CLASS).unwrap();
    let redelivery = sent[0]
        .last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS)
        .unwrap();
    (delay.get_delay(), redelivery.get_retry_count())
}

fn listener(
    sender: &Arc<MockSender>,
    strategy: Arc<dyn RetryStrategyInterface>,
) -> SendFailedMessageForRetryListener {
    SendFailedMessageForRetryListener::new(senders(sender), strategies(strategy))
}

fn failed_event(exception: Throwable) -> WorkerMessageFailedEvent {
    WorkerMessageFailedEvent::new(
        Envelope::new(std_class(), Vec::new()),
        "my_receiver",
        exception,
    )
}

#[test]
fn testNoRetryStrategyCausesNoRetry() {
    let sender = Arc::new(MockSender::default());
    let listener = SendFailedMessageForRetryListener::new(
        senders(&sender),
        Arc::new(ServiceMap::<dyn RetryStrategyInterface>::default()),
    );

    let mut event = failed_event(thrown("Exception", "no!"));

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!(Some(false), sent_for_retry(&event));
    assert_eq!(0, sender.sent().len());
}

#[test]
fn testIsRetryableFalseCausesNoRetry() {
    let sender = Arc::new(MockSender::default());
    let strategy = MultiplierRetryStrategy::new(0, 1000, 2.0, 0, 0.1).unwrap();
    let listener = listener(&sender, Arc::new(strategy));

    let mut event = failed_event(thrown("Exception", "no!"));

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!(Some(false), sent_for_retry(&event));
    assert_eq!(0, sender.sent().len());
}

/// `new HandlerFailedException($envelope, $wrapped)`.
fn handler_failed(wrapped: Vec<Throwable>) -> Throwable {
    HandlerFailedException::new(
        Envelope::new(std_class(), Vec::new()),
        (0..).map(Key::Int).zip(wrapped).collect(),
    )
    .into_throwable()
}

/// `provideRecoverableExceptions()`.
#[rstest]
#[case::direct(recoverable(None, true))]
#[case::recoverable_first(handler_failed(vec![recoverable(None, true), thrown("RuntimeException", "other")]))]
#[case::recoverable_last(handler_failed(vec![thrown("RuntimeException", "other"), recoverable(None, true)]))]
fn testRecoverableStrategyCausesRetry(#[case] exception: Throwable) {
    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(false, 1000);
    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    );

    let mut event = failed_event(exception);

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!((1000, 1), sent_delay_and_retry_count(&sender));
    assert_eq!(0, strategy.is_retryable_calls());
    assert_eq!(1, strategy.get_waiting_time_calls());
    assert_eq!(Some(true), sent_for_retry(&event));
}

#[test]
fn testRecoverableExceptionRetryDelayOverridesStrategy() {
    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(false, 0);
    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    );

    let mut event = failed_event(recoverable(Some(1234), true));

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!((1234, 1), sent_delay_and_retry_count(&sender));
    assert_eq!(0, strategy.is_retryable_calls());
    assert_eq!(0, strategy.get_waiting_time_calls());
}

#[test]
fn testWrappedRecoverableExceptionRetryDelayOverridesStrategy() {
    for (name, retries, expected_delay) in [
        ("one_exception", vec![1235], 1235),
        ("multiple_exceptions", vec![1235, 2000, 1000], 1000),
        ("zero_delay", vec![0, 2000, 1000], 0),
    ] {
        let sender = Arc::new(MockSender::default());
        let strategy = MockRetryStrategy::new(false, 0);
        let listener = listener(
            &sender,
            Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
        );

        let envelope = Envelope::new(std_class(), Vec::new());
        let exception = HandlerFailedException::new(
            envelope.clone(),
            retries
                .iter()
                .enumerate()
                .map(|(i, &retry)| {
                    (
                        Key::Int(i64::try_from(i).unwrap()),
                        recoverable(Some(retry), true),
                    )
                })
                .collect(),
        )
        .into_throwable();
        let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", exception);

        listener.on_message_failed(&mut event).unwrap();

        assert_eq!(
            (expected_delay, 1),
            sent_delay_and_retry_count(&sender),
            "{name}"
        );
        assert_eq!(0, strategy.is_retryable_calls(), "{name}");
        assert_eq!(0, strategy.get_waiting_time_calls(), "{name}");
    }
}

#[test]
fn testRecoverableExceptionWithoutForceRetryRespectsRetryStrategy() {
    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(false, 0);
    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    );

    let mut event = failed_event(recoverable(None, false));

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!(0, sender.sent().len());
    assert_eq!(1, strategy.is_retryable_calls());
    assert_eq!(0, strategy.get_waiting_time_calls());
    assert_eq!(Some(false), sent_for_retry(&event));
}

#[test]
fn testRecoverableExceptionWithoutForceRetryStillUsesItsRetryDelay() {
    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(true, 0);
    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    );

    let mut event = failed_event(recoverable(Some(1234), false));

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!((1234, 1), sent_delay_and_retry_count(&sender));
    assert_eq!(1, strategy.is_retryable_calls());
    assert_eq!(0, strategy.get_waiting_time_calls());
}

#[test]
fn testWrappedRecoverableExceptionWithoutForceRetryRespectsRetryStrategy() {
    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(false, 0);
    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    );

    let envelope = Envelope::new(std_class(), Vec::new());
    let exception = HandlerFailedException::new(
        envelope.clone(),
        vec![(Key::Int(0), recoverable(None, false))],
    )
    .into_throwable();
    let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", exception);

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!(0, sender.sent().len());
    assert_eq!(1, strategy.is_retryable_calls());
    assert_eq!(0, strategy.get_waiting_time_calls());
    assert_eq!(Some(false), sent_for_retry(&event));
}

#[test]
fn testEnvelopeIsSentToTransportOnRetry() {
    let exception = thrown("Exception", "no!");
    let envelope = Envelope::new(std_class(), Vec::new());

    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(true, 1000);

    let event_dispatcher = Arc::new(MockDispatcher::default());

    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    )
    .with_event_dispatcher(Some(
        Arc::clone(&event_dispatcher) as Arc<dyn EventDispatcherInterface>
    ));

    let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", exception);

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!((1000, 1), sent_delay_and_retry_count(&sender));
    assert_eq!(1, strategy.is_retryable_calls());
    assert_eq!(1, strategy.get_waiting_time_calls());
    assert_eq!(1, event_dispatcher.dispatches.load(Ordering::SeqCst));
    assert_eq!(Some(true), sent_for_retry(&event));
}

#[test]
fn testEnvelopeIsSentToTransportOnRetryWithExceptionPassedToRetryStrategy() {
    let exception = thrown("Exception", "no!");
    let envelope = Envelope::new(std_class(), Vec::new());

    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(true, 1000);

    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    );

    let mut event =
        WorkerMessageFailedEvent::new(envelope.clone(), "my_receiver", Arc::clone(&exception));

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!((1000, 1), sent_delay_and_retry_count(&sender));
    assert_eq!(1, strategy.is_retryable_calls());
    assert_eq!(1, strategy.get_waiting_time_calls());
    // ->with($envelope, $exception)
    for (message, throwable) in strategy.arguments.lock().unwrap().iter() {
        assert!(crate::support::same_envelope(&envelope, message));
        assert!(Arc::ptr_eq(&exception, throwable.as_ref().unwrap()));
    }
    assert_eq!(Some(true), sent_for_retry(&event));
}

#[rstest]
#[case(1)]
#[case(2)]
fn testShortRetryHistoryKeepsLatestAttempt(#[case] history_size: usize) {
    let sender = Arc::new(MockSender::default());
    let strategy = MultiplierRetryStrategy::new(3, 1000, 1.0, 0, 0.1).unwrap();
    let listener =
        SendFailedMessageForRetryListener::new(senders(&sender), strategies(Arc::new(strategy)))
            .with_history_size(history_size);
    let envelope = Envelope::new(
        std_class(),
        vec![
            Arc::new(DelayStamp::new(100)),
            Arc::new(RedeliveryStamp::new(1, None)),
            Arc::new(DelayStamp::new(200)),
            Arc::new(RedeliveryStamp::new(2, None)),
        ],
    );

    let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", recoverable(None, true));
    listener.on_message_failed(&mut event).unwrap();

    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert_eq!(history_size, sent[0].all_of(DelayStamp::CLASS).len());
    assert_eq!(history_size, sent[0].all_of(RedeliveryStamp::CLASS).len());
    assert_eq!(3, RedeliveryStamp::get_retry_count_from_envelope(&sent[0]));
}

#[test]
fn testEnvelopeKeepOnlyTheLast10Stamps() {
    let exception = thrown("Exception", "no!");
    let mut stamps: Vec<Stamp> = Vec::new();
    let delay: Stamp = Arc::new(DelayStamp::new(1));
    let redelivery: Stamp = Arc::new(RedeliveryStamp::new(1, None));
    stamps.extend(std::iter::repeat_n(delay, 15));
    stamps.extend(std::iter::repeat_n(redelivery, 3));
    let envelope = Envelope::new(std_class(), stamps);

    let sender = Arc::new(MockSender::default());
    let strategy = MockRetryStrategy::new(true, 1000);

    let listener = listener(
        &sender,
        Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>,
    );

    let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", exception);

    listener.on_message_failed(&mut event).unwrap();

    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert_eq!(10, sent[0].all_of(DelayStamp::CLASS).len());
    assert_eq!(4, sent[0].all_of(RedeliveryStamp::CLASS).len());
    assert_eq!(1, strategy.is_retryable_calls());
    assert_eq!(1, strategy.get_waiting_time_calls());
    assert_eq!(Some(true), sent_for_retry(&event));
}

/// A sender that adds a `TransportMessageIdStamp(123)`.
#[derive(Debug, Default)]
struct IdSender {
    sends: AtomicUsize,
}

impl SenderInterface for IdSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        Ok(envelope.with_stamp(TransportMessageIdStamp::new(
            php2rs_compatibility_tools::value::Value::Int(123),
        )))
    }

    fn class(&self) -> String {
        "MockObject_SenderInterface".to_owned()
    }
}

#[test]
fn testRetriedEnvelopePassesToRetriedEvent() {
    let exception = thrown("Exception", "no!");
    let envelope = Envelope::new(std_class(), Vec::new());

    let sender = Arc::new(IdSender::default());

    let event_dispatcher = Arc::new(MockDispatcher::default());

    let mut sender_locator: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    sender_locator.set(
        "my_receiver",
        Arc::clone(&sender) as Arc<dyn SenderInterface>,
    );

    let strategy = MockRetryStrategy::new(true, 1000);

    let listener = SendFailedMessageForRetryListener::new(
        Arc::new(sender_locator),
        strategies(Arc::clone(&strategy) as Arc<dyn RetryStrategyInterface>),
    )
    .with_event_dispatcher(Some(
        Arc::clone(&event_dispatcher) as Arc<dyn EventDispatcherInterface>
    ));

    let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", exception);

    listener.on_message_failed(&mut event).unwrap();

    assert_eq!(1, sender.sends.load(Ordering::SeqCst));
    assert_eq!(1, event_dispatcher.dispatches.load(Ordering::SeqCst));
    let retried = event_dispatcher.retried.lock().unwrap();
    assert_eq!(1, retried.len());
    assert!(retried[0].last(TransportMessageIdStamp::CLASS).is_some());
    assert_eq!(1, strategy.is_retryable_calls());
    assert_eq!(1, strategy.get_waiting_time_calls());
    assert_eq!(Some(true), sent_for_retry(&event));
}

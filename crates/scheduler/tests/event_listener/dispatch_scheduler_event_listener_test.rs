//! Port of Tests/EventListener/DispatchSchedulerEventListenerTest.php.
//!
//! Upstream: symfony/scheduler Tests/EventListener/DispatchSchedulerEventListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_date::DateTimeImmutable;
use php_value::Value;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_messenger::Envelope;
use symfony_messenger::container::{ContainerInterface, ServiceMap};
use symfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
};
use symfony_messenger::exception::{Result as MessengerResult, thrown};
use symfony_messenger::stamp::HandledStamp;
use symfony_messenger::transport::receiver::ReceiverInterface;
use symfony_scheduler::event::{FailureEvent, PostRunEvent, PreRunEvent};
use symfony_scheduler::event_listener::DispatchSchedulerEventListener;
use symfony_scheduler::generator::MessageContext;
use symfony_scheduler::messenger::{ScheduleProviders, ScheduledStamp};
use symfony_scheduler::{RecurringMessage, ScheduleProviderInterface};

use crate::support::{SomeScheduleProvider, StubTrigger, object, std_class};

/// A `ContainerInterface` stub: `has()` is true and `get()` gives one
/// service, whatever the id; `calls` counts the calls.
struct AnyId<T: ?Sized> {
    service: Arc<T>,
    calls: AtomicUsize,
}

impl<T: ?Sized> AnyId<T> {
    fn new(service: Arc<T>) -> Self {
        Self {
            service,
            calls: AtomicUsize::new(0),
        }
    }
}

impl<T: ?Sized + Send + Sync> ContainerInterface<T> for AnyId<T> {
    fn has(&self, _id: &str) -> bool {
        self.calls.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn get(&self, _id: &str) -> Option<Arc<T>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Some(Arc::clone(&self.service))
    }
}

/// A `ReceiverInterface` mock that counts `reject()` calls with
/// `expected`'s message.
struct RejectCounter {
    expected: Envelope,
    rejected: AtomicUsize,
}

impl ReceiverInterface for RejectCounter {
    fn get(&self, _fetch_size: Option<i64>) -> MessengerResult<Vec<Envelope>> {
        Ok(Vec::new())
    }

    fn ack(&self, _envelope: &Envelope) -> MessengerResult<()> {
        Ok(())
    }

    fn reject(&self, envelope: &Envelope) -> MessengerResult<()> {
        assert!(Arc::ptr_eq(
            self.expected.get_message(),
            envelope.get_message()
        ));
        self.rejected.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn schedule_provider() -> Arc<dyn ScheduleProviderInterface> {
    let default_recurring_message =
        RecurringMessage::trigger(StubTrigger::null().shared(), object("default"));
    Arc::new(SomeScheduleProvider::new(vec![default_recurring_message]))
}

fn scheduled_envelope() -> Envelope {
    let context = MessageContext::new(
        "default",
        "default",
        StubTrigger::null().shared(),
        DateTimeImmutable::now(),
        None,
    );
    Envelope::new(std_class(), Vec::new()).with_stamp(ScheduledStamp::new(context))
}

/// `TestEventListener`: what each scheduler event held.
#[derive(Default)]
struct Seen {
    pre_run: bool,
    post_run_result: Option<Value>,
    failure: Option<(String, String)>,
}

#[test]
fn testDispatchSchedulerEvents() {
    let mut schedule_provider_locator = ServiceMap::default();
    schedule_provider_locator.set("default", schedule_provider());
    let schedule_provider_locator: ScheduleProviders = Arc::new(schedule_provider_locator);

    let envelope = scheduled_envelope();

    let event_dispatcher = Arc::new(EventDispatcher::new());
    let listener = DispatchSchedulerEventListener::new(
        schedule_provider_locator,
        Arc::clone(&event_dispatcher) as _,
        None,
    );
    let mut worker_received_event = WorkerMessageReceivedEvent::new(envelope.clone(), "default");
    let worker_handled_event = WorkerMessageHandledEvent::new(
        envelope.with_stamp(HandledStamp::new(Value::from("result"), "handlerName")),
        "default",
    );
    let worker_failed_event =
        WorkerMessageFailedEvent::new(envelope, "default", thrown("Exception", "failed"));
    let seen = Arc::new(Mutex::new(Seen::default()));

    let second_listener = Arc::clone(&seen);
    event_dispatcher
        .add_listener(
            PreRunEvent::CLASS,
            Listener::closure(move |event, _, _| {
                second_listener.lock().unwrap().pre_run =
                    event.downcast_mut::<PreRunEvent>().is_some();
                Ok(())
            }),
            0,
        )
        .unwrap();
    let second_listener = Arc::clone(&seen);
    event_dispatcher
        .add_listener(
            PostRunEvent::CLASS,
            Listener::closure(move |event, _, _| {
                second_listener.lock().unwrap().post_run_result = event
                    .downcast_mut::<PostRunEvent>()
                    .map(|event| event.get_result().clone());
                Ok(())
            }),
            0,
        )
        .unwrap();
    let second_listener = Arc::clone(&seen);
    event_dispatcher
        .add_listener(
            FailureEvent::CLASS,
            Listener::closure(move |event, _, _| {
                second_listener.lock().unwrap().failure =
                    event.downcast_mut::<FailureEvent>().map(|event| {
                        let error = event.get_error();
                        (error.class_name().to_owned(), error.message().to_owned())
                    });
                Ok(())
            }),
            0,
        )
        .unwrap();
    listener
        .on_message_received(&mut worker_received_event)
        .unwrap();
    listener.on_message_handled(&worker_handled_event).unwrap();
    listener.on_message_failed(&worker_failed_event).unwrap();

    let seen = seen.lock().unwrap();
    assert!(seen.pre_run);
    assert_eq!(Some(Value::from("result")), seen.post_run_result);
    assert_eq!(
        Some(("Exception".to_owned(), "failed".to_owned())),
        seen.failure
    );
}

#[test]
fn testCanceledMessageIsRejected() {
    let schedule_provider_locator: ScheduleProviders = Arc::new(AnyId::new(schedule_provider()));

    let envelope = scheduled_envelope();

    let receiver = Arc::new(RejectCounter {
        expected: envelope.clone(),
        rejected: AtomicUsize::new(0),
    });
    let receiver_locator = Arc::new(AnyId::new(
        Arc::clone(&receiver) as Arc<dyn ReceiverInterface>
    ));

    let event_dispatcher = Arc::new(EventDispatcher::new());
    let listener = DispatchSchedulerEventListener::new(
        schedule_provider_locator,
        Arc::clone(&event_dispatcher) as _,
        Some(receiver_locator),
    );
    event_dispatcher
        .add_listener(
            PreRunEvent::CLASS,
            Listener::closure(|event, _, _| {
                if let Some(event) = event.downcast_mut::<PreRunEvent>() {
                    event.should_cancel(Some(true));
                }
                Ok(())
            }),
            0,
        )
        .unwrap();

    let mut worker_received_event = WorkerMessageReceivedEvent::new(envelope, "async");
    listener
        .on_message_received(&mut worker_received_event)
        .unwrap();

    assert!(!worker_received_event.should_handle(None));
    assert_eq!(1, receiver.rejected.load(Ordering::SeqCst));
}

#[test]
fn testNotCanceledMessageIsNotRejected() {
    let schedule_provider_locator: ScheduleProviders = Arc::new(AnyId::new(schedule_provider()));

    let envelope = scheduled_envelope();

    let receiver: Arc<dyn ReceiverInterface> = Arc::new(RejectCounter {
        expected: envelope.clone(),
        rejected: AtomicUsize::new(0),
    });
    let receiver_locator = Arc::new(AnyId::new(receiver));

    let listener = DispatchSchedulerEventListener::new(
        schedule_provider_locator,
        Arc::new(EventDispatcher::new()),
        Some(Arc::clone(&receiver_locator) as _),
    );

    let mut worker_received_event = WorkerMessageReceivedEvent::new(envelope, "async");
    listener
        .on_message_received(&mut worker_received_event)
        .unwrap();

    assert!(worker_received_event.should_handle(None));
    assert_eq!(0, receiver_locator.calls.load(Ordering::SeqCst));
}

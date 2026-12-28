//! Port of EventListener/DispatchSchedulerEventListener.php: the messenger
//! worker events of a scheduled message become the scheduler's
//! `PreRunEvent`, `PostRunEvent` and `FailureEvent`.
//!
//! Upstream: symfony/scheduler EventListener/DispatchSchedulerEventListener.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface as ListenerDispatcher, EventObject, EventSubscriber,
    Subscription, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, Throwable as DispatchError};
use symfony_messenger::Envelope;
use symfony_messenger::container::ContainerInterface;
use symfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
};
use symfony_messenger::redispatch_message::RedispatchMessage;
use symfony_messenger::stamp::{HandledStamp, stamp_as};
use symfony_messenger::transport::receiver::ReceiverInterface;

use crate::event::{FailureEvent, PostRunEvent, PreRunEvent};
use crate::messenger::{ScheduleProviders, ScheduledStamp, SchedulerThrowable, register_classes};
use crate::schedule::Schedule;

/// The receivers by transport name (a service locator).
pub type Receivers = Arc<dyn ContainerInterface<dyn ReceiverInterface>>;

/// `DispatchSchedulerEventListener`.
pub struct DispatchSchedulerEventListener {
    schedule_provider_locator: ScheduleProviders,
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
    receiver_locator: Option<Receivers>,
}

impl fmt::Debug for DispatchSchedulerEventListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DispatchSchedulerEventListener")
            .finish_non_exhaustive()
    }
}

impl DispatchSchedulerEventListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Scheduler\\EventListener\\DispatchSchedulerEventListener";

    /// `new DispatchSchedulerEventListener($scheduleProviderLocator,
    /// $eventDispatcher, $receiverLocator)`.
    pub fn new(
        schedule_provider_locator: ScheduleProviders,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
        receiver_locator: Option<Receivers>,
    ) -> Self {
        register_classes();
        Self {
            schedule_provider_locator,
            event_dispatcher,
            receiver_locator,
        }
    }

    /// `onMessageHandled($event)`.
    ///
    /// # Errors
    ///
    /// What a scheduler listener throws.
    pub fn on_message_handled(
        &self,
        event: &WorkerMessageHandledEvent,
    ) -> Result<(), DispatchError> {
        let envelope = event.get_envelope();
        let Some(stamp) = self.get_scheduled_stamp(envelope) else {
            return Ok(());
        };
        let Some(provider) = self
            .schedule_provider_locator
            .get(&stamp.message_context.name)
        else {
            return Ok(());
        };
        let schedule = provider.get_schedule();
        let result = envelope
            .last_of::<HandledStamp>(HandledStamp::CLASS)
            .map_or(Value::Null, |handled| handled.get_result().clone());
        let mut post_run = PostRunEvent::new(
            Arc::clone(&schedule),
            stamp.message_context,
            Self::get_message(envelope),
            result,
        );
        self.dispatch(&schedule, &mut post_run)
    }

    /// `onMessageReceived($event)`.
    ///
    /// # Errors
    ///
    /// What a scheduler listener or the receiver's `reject()` throws.
    pub fn on_message_received(
        &self,
        event: &mut WorkerMessageReceivedEvent,
    ) -> Result<(), DispatchError> {
        let envelope = event.get_envelope().clone();
        let Some(stamp) = self.get_scheduled_stamp(&envelope) else {
            return Ok(());
        };
        let Some(provider) = self
            .schedule_provider_locator
            .get(&stamp.message_context.name)
        else {
            return Ok(());
        };
        let schedule = provider.get_schedule();
        let mut pre_run = PreRunEvent::new(
            Arc::clone(&schedule),
            stamp.message_context,
            Self::get_message(&envelope),
        );
        self.dispatch(&schedule, &mut pre_run)?;

        if pre_run.should_cancel(None) {
            event.should_handle(Some(false));
            let receiver_name = event.get_receiver_name().to_owned();
            if let Some(locator) = &self.receiver_locator
                && locator.has(&receiver_name)
                && let Some(receiver) = locator.get(&receiver_name)
            {
                receiver.reject(&envelope).map_err(|e| {
                    Box::new(symfony_messenger::exception::ThrowableError(e)) as DispatchError
                })?;
            }
        }
        Ok(())
    }

    /// `onMessageFailed($event)`.
    ///
    /// # Errors
    ///
    /// What a scheduler listener throws.
    pub fn on_message_failed(&self, event: &WorkerMessageFailedEvent) -> Result<(), DispatchError> {
        let envelope = event.get_envelope();
        let Some(stamp) = self.get_scheduled_stamp(envelope) else {
            return Ok(());
        };
        let Some(provider) = self
            .schedule_provider_locator
            .get(&stamp.message_context.name)
        else {
            return Ok(());
        };
        let schedule = provider.get_schedule();
        let mut failure = FailureEvent::new(
            Arc::clone(&schedule),
            stamp.message_context,
            Self::get_message(envelope),
            SchedulerThrowable::error_of(event.get_throwable()),
        );
        self.dispatch(&schedule, &mut failure)
    }

    /// Notifies the listeners of the application, then the ones registered
    /// on the schedule itself.
    fn dispatch(
        &self,
        schedule: &Schedule,
        event: &mut dyn EventObject,
    ) -> Result<(), DispatchError> {
        self.event_dispatcher.dispatch(event, None)?;
        match schedule.get_event_dispatcher() {
            Some(listeners) => listeners.dispatch(event, None),
            None => Ok(()),
        }
    }

    /// The message of the envelope, unwrapped when a scheduler transport
    /// redispatches it, so that listeners always get the scheduled message.
    fn get_message(envelope: &Envelope) -> Object {
        let message = envelope.get_message();
        let Some(redispatch) = RedispatchMessage::of(message) else {
            return Arc::clone(message);
        };
        redispatch.envelope.downcast_ref::<Envelope>().map_or_else(
            || Arc::clone(&redispatch.envelope),
            |envelope| Arc::clone(envelope.get_message()),
        )
    }

    fn get_scheduled_stamp(&self, envelope: &Envelope) -> Option<ScheduledStamp> {
        let stamp = envelope.last(ScheduledStamp::CLASS)?;
        let stamp = stamp_as::<ScheduledStamp>(&stamp)?.clone();
        self.schedule_provider_locator
            .has(&stamp.message_context.name)
            .then_some(stamp)
    }
}

/// `$event` as `T`, or PHP's `TypeError` for argument #1 of `$method`.
fn event_as<'a, T: EventObject>(
    event: &'a mut dyn EventObject,
    method: &str,
    expected: &str,
) -> Result<&'a mut T, DispatchError> {
    let given = event.class();
    event.downcast_mut::<T>().ok_or_else(|| {
        format!(
            "{}::{method}(): Argument #1 ($event) must be of type {expected}, {given} given",
            DispatchSchedulerEventListener::CLASS
        )
        .into()
    })
}

impl Callable for DispatchSchedulerEventListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn ListenerDispatcher,
    ) -> Result<(), DispatchError> {
        match method {
            "onMessageReceived" => self.on_message_received(event_as(
                event,
                method,
                WorkerMessageReceivedEvent::CLASS,
            )?),
            "onMessageHandled" => {
                self.on_message_handled(event_as(event, method, WorkerMessageHandledEvent::CLASS)?)
            }
            "onMessageFailed" => {
                self.on_message_failed(event_as(event, method, WorkerMessageFailedEvent::CLASS)?)
            }
            other => Err(UndefinedMethod::error(Self::CLASS, other)),
        }
    }
}

impl EventSubscriber for DispatchSchedulerEventListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![
            (
                WorkerMessageReceivedEvent::CLASS,
                Subscription::Method("onMessageReceived"),
            ),
            (
                WorkerMessageHandledEvent::CLASS,
                Subscription::Method("onMessageHandled"),
            ),
            (
                WorkerMessageFailedEvent::CLASS,
                Subscription::Method("onMessageFailed"),
            ),
        ]
    }
}

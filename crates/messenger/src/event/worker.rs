//! Port of the worker events of Symfony\Component\Messenger\Event.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Event/AbstractWorkerMessageEvent.php Event/WorkerMessageFailedEvent.php Event/WorkerMessageHandledEvent.php Event/WorkerMessageReceivedEvent.php Event/WorkerMessageRetriedEvent.php Event/WorkerMessageSkipEvent.php Event/WorkerRateLimitedEvent.php Event/WorkerRunningEvent.php Event/WorkerStartedEvent.php Event/WorkerStoppedEvent.php Event/WorkerTransportCoolingDownEvent.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventObject;
use symfony_rate_limiter::LimiterInterface;

use crate::Envelope;
use crate::cooldown::CooldownStatus;
use crate::exception::Throwable;
use crate::stamp::Stamp;
use crate::worker::Worker;

/// `AbstractWorkerMessageEvent`: the envelope and the receiver's name.
macro_rules! worker_message_event {
    ($(#[$meta:meta])* $name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone)]
        pub struct $name {
            envelope: Envelope,
            receiver_name: String,
            $($field: $ty,)*
        }

        impl $name {
            pub const CLASS: &'static str =
                concat!("Symfony\\Component\\Messenger\\Event\\", stringify!($name));

            /// `getEnvelope()`.
            pub const fn get_envelope(&self) -> &Envelope {
                &self.envelope
            }

            /// `getReceiverName()`.
            pub fn get_receiver_name(&self) -> &str {
                &self.receiver_name
            }

            /// `addStamps(...$stamps)`.
            pub fn add_stamps(&mut self, stamps: impl IntoIterator<Item = Stamp>) {
                self.envelope = self.envelope.with(stamps);
            }

            /// The envelope, as listeners left it.
            pub fn into_envelope(self) -> Envelope {
                self.envelope
            }
        }

        impl EventObject for $name {
            fn class(&self) -> &'static str {
                Self::CLASS
            }
        }
    };
}

worker_message_event! {
    /// `WorkerMessageFailedEvent`.
    WorkerMessageFailedEvent { throwable: Throwable, will_retry: bool }
}

impl WorkerMessageFailedEvent {
    /// `new WorkerMessageFailedEvent($envelope, $receiverName, $error)`.
    pub fn new(envelope: Envelope, receiver_name: impl Into<String>, error: Throwable) -> Self {
        Self {
            envelope,
            receiver_name: receiver_name.into(),
            throwable: error,
            will_retry: false,
        }
    }

    /// `getThrowable()`.
    pub const fn get_throwable(&self) -> &Throwable {
        &self.throwable
    }

    /// `willRetry()`.
    pub const fn will_retry(&self) -> bool {
        self.will_retry
    }

    /// `setForRetry()`.
    pub fn set_for_retry(&mut self) {
        self.will_retry = true;
    }
}

worker_message_event! {
    /// `WorkerMessageHandledEvent`.
    WorkerMessageHandledEvent {}
}

worker_message_event! {
    /// `WorkerMessageReceivedEvent`.
    WorkerMessageReceivedEvent { should_handle: bool }
}

impl WorkerMessageReceivedEvent {
    /// `shouldHandle($shouldHandle)`: sets the flag when given; gives it.
    pub fn should_handle(&mut self, should_handle: Option<bool>) -> bool {
        if let Some(should_handle) = should_handle {
            self.should_handle = should_handle;
        }
        self.should_handle
    }
}

worker_message_event! {
    /// `WorkerMessageRetriedEvent`.
    WorkerMessageRetriedEvent {}
}

worker_message_event! {
    /// `WorkerMessageSkipEvent`.
    WorkerMessageSkipEvent {}
}

macro_rules! plain_message_event_new {
    ($($name:ident),*) => {
        $(
            impl $name {
                #[doc = concat!("`new ", stringify!($name), "($envelope, $receiverName)`.")]
                pub fn new(envelope: Envelope, receiver_name: impl Into<String>) -> Self {
                    Self { envelope, receiver_name: receiver_name.into() }
                }
            }
        )*
    };
}

plain_message_event_new!(
    WorkerMessageHandledEvent,
    WorkerMessageRetriedEvent,
    WorkerMessageSkipEvent
);

impl WorkerMessageReceivedEvent {
    /// `new WorkerMessageReceivedEvent($envelope, $receiverName)`.
    pub fn new(envelope: Envelope, receiver_name: impl Into<String>) -> Self {
        Self {
            envelope,
            receiver_name: receiver_name.into(),
            should_handle: true,
        }
    }
}

/// `WorkerRateLimitedEvent`.
#[derive(Clone)]
pub struct WorkerRateLimitedEvent {
    limiter: Arc<dyn LimiterInterface>,
    transport_name: String,
}

impl WorkerRateLimitedEvent {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Event\\WorkerRateLimitedEvent";

    /// `new WorkerRateLimitedEvent($limiter, $transportName)`.
    pub fn new(limiter: Arc<dyn LimiterInterface>, transport_name: impl Into<String>) -> Self {
        Self {
            limiter,
            transport_name: transport_name.into(),
        }
    }

    /// `getLimiter()`.
    pub fn get_limiter(&self) -> &Arc<dyn LimiterInterface> {
        &self.limiter
    }

    /// `getTransportName()`.
    pub fn get_transport_name(&self) -> &str {
        &self.transport_name
    }
}

impl EventObject for WorkerRateLimitedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

/// `WorkerRunningEvent`.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two independent flags, isWorkerIdle and skipSleep"
)]
pub struct WorkerRunningEvent {
    worker: Worker,
    is_worker_idle: bool,
    skip_sleep: bool,
}

impl WorkerRunningEvent {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Event\\WorkerRunningEvent";

    /// `new WorkerRunningEvent($worker, $isWorkerIdle)`.
    pub const fn new(worker: Worker, is_worker_idle: bool) -> Self {
        Self {
            worker,
            is_worker_idle,
            skip_sleep: false,
        }
    }

    /// `getWorker()`.
    pub const fn get_worker(&self) -> &Worker {
        &self.worker
    }

    /// `isWorkerIdle()`.
    pub const fn is_worker_idle(&self) -> bool {
        self.is_worker_idle
    }

    /// `skipSleep()` (symfony/messenger v8.1.15): tells an idle worker to
    /// poll its receivers again right away instead of sleeping. Meant for
    /// listeners that block until a message is available, e.g. on a
    /// database notification.
    pub const fn skip_sleep(&mut self) {
        self.skip_sleep = true;
    }

    /// `shouldSkipSleep()` (symfony/messenger v8.1.15).
    pub const fn should_skip_sleep(&self) -> bool {
        self.skip_sleep
    }
}

impl EventObject for WorkerRunningEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

/// `WorkerStartedEvent`.
#[derive(Clone)]
pub struct WorkerStartedEvent {
    worker: Worker,
    deadline: Option<f64>,
    idle_timeout: i64,
}

impl WorkerStartedEvent {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Event\\WorkerStartedEvent";

    /// `new WorkerStartedEvent($worker, $deadline, $idleTimeout)`.
    pub const fn new(worker: Worker, deadline: Option<f64>, idle_timeout: i64) -> Self {
        Self {
            worker,
            deadline,
            idle_timeout,
        }
    }

    /// `getWorker()`.
    pub const fn get_worker(&self) -> &Worker {
        &self.worker
    }

    /// `getDeadline()`.
    pub const fn get_deadline(&self) -> Option<f64> {
        self.deadline
    }

    /// `getIdleTimeout()`.
    pub const fn get_idle_timeout(&self) -> i64 {
        self.idle_timeout
    }
}

impl EventObject for WorkerStartedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

/// `WorkerStoppedEvent`.
#[derive(Clone)]
pub struct WorkerStoppedEvent {
    worker: Worker,
}

impl WorkerStoppedEvent {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Event\\WorkerStoppedEvent";

    /// `new WorkerStoppedEvent($worker)`.
    pub const fn new(worker: Worker) -> Self {
        Self { worker }
    }

    /// `getWorker()`.
    pub const fn get_worker(&self) -> &Worker {
        &self.worker
    }
}

impl EventObject for WorkerStoppedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

/// `WorkerTransportCoolingDownEvent` (final): the worker starts skipping a
/// transport because its cooldown strategy says it is cooling down.
#[derive(Debug, Clone)]
pub struct WorkerTransportCoolingDownEvent {
    transport_name: String,
    status: CooldownStatus,
}

impl WorkerTransportCoolingDownEvent {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Event\\WorkerTransportCoolingDownEvent";

    /// `new WorkerTransportCoolingDownEvent($transportName, $status)`.
    pub fn new(transport_name: impl Into<String>, status: CooldownStatus) -> Self {
        Self {
            transport_name: transport_name.into(),
            status,
        }
    }

    /// `getTransportName()`.
    pub fn get_transport_name(&self) -> &str {
        &self.transport_name
    }

    /// `getStatus()`.
    pub const fn get_status(&self) -> &CooldownStatus {
        &self.status
    }
}

impl EventObject for WorkerTransportCoolingDownEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}

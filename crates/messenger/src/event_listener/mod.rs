//! Port of the event listeners of Symfony\Component\Messenger\EventListener.
//!
//! Each listener has its PHP methods, and is an [`EventSubscriber`] whose
//! [`Callable::call`] runs them by name.
//!
//! [`EventSubscriber`]: symfony_event_dispatcher::EventSubscriber
//! [`Callable::call`]: symfony_event_dispatcher::Callable::call
//!
//! Upstream: none

mod add_error_details_stamp;
mod dispatch_on_failure;
mod dispatch_pcntl_signal;
#[cfg(feature = "lock")]
mod release_deduplication_lock_on_failure;
mod reset_services;
mod send_failed_message_for_retry;
mod send_failed_message_to_failure_transport;
mod stop_worker;
mod stop_worker_on_restart_signal;

pub use add_error_details_stamp::AddErrorDetailsStampListener;
pub use dispatch_on_failure::DispatchOnFailureListener;
pub use dispatch_pcntl_signal::DispatchPcntlSignalListener;
#[cfg(feature = "lock")]
pub use release_deduplication_lock_on_failure::ReleaseDeduplicationLockOnFailureListener;
pub use reset_services::ResetServicesListener;
pub use send_failed_message_for_retry::SendFailedMessageForRetryListener;
pub use send_failed_message_to_failure_transport::SendFailedMessageToFailureTransportListener;
pub(crate) use stop_worker::resident_memory;
pub use stop_worker::{
    StopWorkerOnCustomStopExceptionListener, StopWorkerOnFailureLimitListener,
    StopWorkerOnIdleListener, StopWorkerOnMemoryLimitListener, StopWorkerOnMessageLimitListener,
    StopWorkerOnTimeLimitListener,
};
pub(crate) use stop_worker_on_restart_signal::cache_exception;
pub use stop_worker_on_restart_signal::{
    CacheException, RestartSignalPool, StopWorkerOnRestartSignalListener,
};
use symfony_event_dispatcher::EventObject;

/// The `TypeError` PHP throws when a listener method gets another event.
#[derive(Debug)]
pub(crate) struct ListenerTypeError(pub(crate) String);

impl std::fmt::Display for ListenerTypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ListenerTypeError {}

/// `$event` as `T`, or PHP's `TypeError` for argument #1 of `$method`.
pub(crate) fn event_as<'a, T: EventObject>(
    event: &'a mut dyn EventObject,
    class: &str,
    method: &str,
    expected: &str,
) -> Result<&'a mut T, symfony_event_dispatcher::Throwable> {
    let given = event.class();
    event.downcast_mut::<T>().ok_or_else(|| {
        Box::new(ListenerTypeError(format!(
            "{class}::{method}(): Argument #1 ($event) must be of type {expected}, {given} given"
        ))) as symfony_event_dispatcher::Throwable
    })
}

/// What a listener method returns: nothing, or what it throws.
pub(crate) trait ListenerResult {
    fn into_listener_result(self) -> Result<(), symfony_event_dispatcher::Throwable>;
}

impl ListenerResult for () {
    fn into_listener_result(self) -> Result<(), symfony_event_dispatcher::Throwable> {
        Ok(())
    }
}

impl ListenerResult for crate::exception::Result<()> {
    fn into_listener_result(self) -> Result<(), symfony_event_dispatcher::Throwable> {
        self.map_err(|e| {
            Box::new(crate::exception::ThrowableError(e)) as symfony_event_dispatcher::Throwable
        })
    }
}

/// Implements [`Callable`](symfony_event_dispatcher::Callable) and
/// [`EventSubscriber`](symfony_event_dispatcher::EventSubscriber) for a
/// listener: its PHP methods, each with its event type and Rust method.
macro_rules! subscriber {
    (
        $listener:ty, $class:expr,
        [ $(
            $event:ty => $php:literal => $method:ident
            $(, $priority:literal)?
            $(, keyed $keyed:literal, before [$($before:expr),*], after [$($after:expr),*])? ;
        )* ]
    ) => {
        impl symfony_event_dispatcher::Callable for $listener {
            fn class(&self) -> &'static str {
                $class
            }

            fn call(
                &self,
                method: &str,
                event: &mut dyn symfony_event_dispatcher::EventObject,
                _event_name: &str,
                _dispatcher: &dyn symfony_event_dispatcher::EventDispatcherInterface,
            ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
                // one PHP method can listen to more than one event
                $(
                    if method == $php
                        && let Some(event) = event.downcast_mut::<$event>()
                    {
                        return $crate::event_listener::ListenerResult::into_listener_result(
                            self.$method(event),
                        );
                    }
                )*
                $(
                    if method == $php {
                        $crate::event_listener::event_as::<$event>(
                            event, $class, $php, <$event>::CLASS,
                        )?;
                    }
                )*
                std::result::Result::Err(symfony_event_dispatcher::UndefinedMethod::error($class, method))
            }
        }

        impl $listener {
            /// `getSubscribedEvents()`.
            pub(crate) fn subscriptions()
            -> Vec<(&'static str, symfony_event_dispatcher::Subscription)> {
                vec![$(
                    (
                        <$event>::CLASS,
                        subscriber!(
                            @subscription $php $(, $priority)?
                            $(, keyed $keyed, before [$($before),*], after [$($after),*])?
                        ),
                    ),
                )*]
            }
        }

        impl symfony_event_dispatcher::EventSubscriber for $listener {
            fn subscribed_events(
                &self,
            ) -> Vec<(&'static str, symfony_event_dispatcher::Subscription)> {
                Self::subscriptions()
            }
        }
    };
    (@subscription $php:literal) => {
        symfony_event_dispatcher::Subscription::Method($php)
    };
    (@subscription $php:literal, keyed $priority:literal, before [$($before:expr),*], after [$($after:expr),*]) => {
        symfony_event_dispatcher::Subscription::Keyed(symfony_event_dispatcher::SubscribedMethod {
            method: $php,
            priority: Some($priority),
            before: vec![$($before),*],
            after: vec![$($after),*],
        })
    };
    (@subscription $php:literal, $priority:literal) => {
        symfony_event_dispatcher::Subscription::Prioritized($php, $priority)
    };
}

pub(crate) use subscriber;

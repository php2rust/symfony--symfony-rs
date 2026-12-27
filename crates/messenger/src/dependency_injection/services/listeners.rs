//! The event listener services of `messenger.php`, each a subscriber
//! whose `getSubscribedEvents()` `RegisterListenersPass` reads from the
//! class registry, and the services over the cache pool of the restart
//! signal.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_cache::adapter::AdapterInterface;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::bundle_support::{Service, config};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::object::arc_of;
use symfony_dependency_injection::services_resetter::{
    SERVICES_RESETTER_INTERFACE, ServicesResetter, ServicesResetterInterface,
};
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, callable_of, declare_subscriber, dispatcher_of,
};
use symfony_event_dispatcher::{Callable, EventObject, EventSubscriber, Subscription};

use super::{
    LocatorContainer, add, argument, middleware, retry_strategy_of, sender_of, type_error,
};
use crate::WorkerRestarter;
use crate::event::{WorkerMessageReceivedEvent, WorkerRunningEvent};
use crate::event_listener::{
    AddErrorDetailsStampListener, DispatchOnFailureListener, ResetServicesListener,
    RestartSignalPool, SendFailedMessageForRetryListener,
    SendFailedMessageToFailureTransportListener, StopWorkerOnCustomStopExceptionListener,
    StopWorkerOnRestartSignalListener,
};

/// A subscriber service as a PHP value.
fn subscriber(listener: impl EventSubscriber + 'static) -> Value {
    CallableObject::subscriber(Arc::new(listener)).into_value()
}

/// A cache pool service as the pool of the restart signal.
struct CachePool(Arc<dyn AdapterInterface>);

impl RestartSignalPool for CachePool {
    fn hit(&self, key: &str) -> crate::exception::Result<Option<Value>> {
        RestartSignalPool::hit(&*self.0, key)
    }

    fn hits(&self, keys: &[String]) -> crate::exception::Result<Vec<Value>> {
        RestartSignalPool::hits(&*self.0, keys)
    }

    fn set_and_save(&self, key: &str, value: Value) -> crate::exception::Result<bool> {
        RestartSignalPool::set_and_save(&*self.0, key, value)
    }
}

/// The pool argument at `position` (from 0) of a service over the
/// restart signal.
pub(super) fn restart_signal_pool(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
) -> Result<Arc<dyn RestartSignalPool>> {
    let value = argument(arguments, position, name);
    let pool = pool_of(&value).ok_or_else(|| {
        type_error(
            &format!("{class}::__construct"),
            position + 1,
            name,
            "Psr\\Cache\\CacheItemPoolInterface",
            &value,
        )
    })?;
    Ok(Arc::new(CachePool(pool)))
}

/// `new SendFailedMessageForRetryListener($sendersLocator,
/// $retryStrategyLocator, $logger, $eventDispatcher, $historySize)`.
fn new_send_failed_message_for_retry(arguments: &PhpArray) -> Value {
    let senders = Arc::new(LocatorContainer {
        locator: argument(arguments, 0, "sendersLocator"),
        convert: sender_of,
    });
    let strategies = Arc::new(LocatorContainer {
        locator: argument(arguments, 1, "retryStrategyLocator"),
        convert: retry_strategy_of,
    });
    let mut listener = SendFailedMessageForRetryListener::new(senders, strategies)
        .with_logger(logger_of(&argument(arguments, 2, "logger")))
        .with_event_dispatcher(dispatcher_of(&argument(arguments, 3, "eventDispatcher")));
    if let Value::Int(size) = argument(arguments, 4, "historySize") {
        listener = listener.with_history_size(usize::try_from(size).unwrap_or_default());
    }
    subscriber(listener)
}

/// `new SendFailedMessageToFailureTransportListener($failureSenders,
/// $logger, $failureTransportsByName)`.
fn new_send_failed_message_to_failure_transport(arguments: &PhpArray) -> Value {
    let senders = Arc::new(LocatorContainer {
        locator: argument(arguments, 0, "failureSenders"),
        convert: sender_of,
    });
    let by_name = argument(arguments, 2, "failureTransportsByName")
        .as_array()
        .map_or_default(|names| {
            names
                .iter()
                .map(|(name, transport)| (config::key(name), config::string(transport)))
                .collect()
        });
    subscriber(SendFailedMessageToFailureTransportListener::new(
        senders,
        logger_of(&argument(arguments, 1, "logger")),
        by_name,
    ))
}

/// `new DispatchOnFailureListener($bus, $logger)`.
fn new_dispatch_on_failure(arguments: &PhpArray) -> Result<Value> {
    let bus = middleware::bus_argument(arguments, DispatchOnFailureListener::CLASS, 0, "bus")?;
    let logger = logger_of(&argument(arguments, 1, "logger"));
    Ok(subscriber(DispatchOnFailureListener::new(bus, logger)))
}

/// `new StopWorkerOnRestartSignalListener($cachePool, $logger)`.
fn new_stop_worker_on_restart_signal(arguments: &PhpArray) -> Result<Value> {
    let class = StopWorkerOnRestartSignalListener::CLASS;
    let pool = restart_signal_pool(arguments, class, 0, "cachePool")?;
    let logger = logger_of(&argument(arguments, 1, "logger"));
    Ok(subscriber(StopWorkerOnRestartSignalListener::new(
        pool, logger,
    )))
}

/// `new WorkerRestarter($restartSignalCachePool)`.
fn new_worker_restarter(arguments: &PhpArray) -> Result<Value> {
    let class = WorkerRestarter::CLASS;
    let pool = restart_signal_pool(arguments, class, 0, "restartSignalCachePool")?;
    Ok(Service::new(class, WorkerRestarter::new(pool)).into_value())
}

/// `new ResetServicesListener($servicesResetter)`.
fn new_reset_services(arguments: &PhpArray) -> Result<Value> {
    let resetter = argument(arguments, 0, "servicesResetter");
    let resetter: Arc<dyn ServicesResetterInterface> = arc_of::<ServicesResetter>(&resetter)
        .ok_or_else(|| {
            type_error(
                &format!("{}::__construct", ResetServicesListener::CLASS),
                1,
                "servicesResetter",
                SERVICES_RESETTER_INTERFACE,
                &resetter,
            )
        })?;
    Ok(subscriber(ResetServicesListener::new(resetter)))
}

/// The `ResetServicesListener` a PHP value holds, if it is one.
#[cfg_attr(
    not(feature = "console"),
    expect(dead_code, reason = "only messenger:consume takes the listener")
)]
pub(super) fn reset_services_listener_of(value: &Value) -> Option<Arc<ResetServicesListener>> {
    let listener: Arc<dyn std::any::Any + Send + Sync> = callable_of(value)?;
    listener.downcast().ok()
}

/// `new ReleaseDeduplicationLockOnFailureListener($lockFactory)`
/// (feature `lock`).
#[cfg(feature = "lock")]
fn new_release_deduplication_lock(arguments: &PhpArray) -> Result<Value> {
    use symfony_lock::dependency_injection::{LOCK_FACTORY, lock_factory_of};

    use crate::event_listener::ReleaseDeduplicationLockOnFailureListener;

    let factory = argument(arguments, 0, "lockFactory");
    let factory = lock_factory_of(&factory).ok_or_else(|| {
        type_error(
            &format!(
                "{}::__construct",
                ReleaseDeduplicationLockOnFailureListener::CLASS
            ),
            1,
            "lockFactory",
            LOCK_FACTORY,
            &factory,
        )
    })?;
    Ok(subscriber(ReleaseDeduplicationLockOnFailureListener::new(
        factory,
    )))
}

/// `ResetMemoryUsageListener`: its methods call `gc_collect_cycles()` and
/// `memory_reset_peak_usage()`, which have no effect without PHP's memory
/// manager.
struct ResetMemoryUsageListener;

impl ResetMemoryUsageListener {
    const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\ResetMemoryUsageListener";

    fn subscriptions() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                WorkerMessageReceivedEvent::CLASS,
                Subscription::Prioritized("resetBefore", -1024),
            ),
            (
                WorkerRunningEvent::CLASS,
                Subscription::Prioritized("collectAfter", -1024),
            ),
        ]
    }
}

impl Callable for ResetMemoryUsageListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn symfony_event_dispatcher::EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "resetBefore" | "collectAfter" => Ok(()),
            other => Err(symfony_event_dispatcher::UndefinedMethod::error(
                Self::CLASS,
                other,
            )),
        }
    }
}

impl EventSubscriber for ResetMemoryUsageListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::subscriptions()
    }
}

/// Declares the listeners, their events and their constructors to
/// `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    macro_rules! declare {
        ($($(#[$attribute:meta])* $listener:ty => $new:expr;)*) => {
            $(
                $(#[$attribute])*
                {
                    add(registry, <$listener>::CLASS, $new);
                    declare_subscriber(registry, <$listener>::CLASS, <$listener>::subscriptions());
                }
            )*
        };
    }

    declare! {
        AddErrorDetailsStampListener => |_| Ok(subscriber(AddErrorDetailsStampListener::new()));
        SendFailedMessageForRetryListener => |a| Ok(new_send_failed_message_for_retry(a));
        SendFailedMessageToFailureTransportListener =>
            |a| Ok(new_send_failed_message_to_failure_transport(a));
        DispatchOnFailureListener => new_dispatch_on_failure;
        StopWorkerOnRestartSignalListener => new_stop_worker_on_restart_signal;
        StopWorkerOnCustomStopExceptionListener =>
            |_| Ok(subscriber(StopWorkerOnCustomStopExceptionListener::new()));
        ResetServicesListener => new_reset_services;
        ResetMemoryUsageListener => |_| Ok(subscriber(ResetMemoryUsageListener));
        #[cfg(feature = "lock")]
        crate::event_listener::ReleaseDeduplicationLockOnFailureListener =>
            new_release_deduplication_lock;
        #[cfg(feature = "console")]
        crate::event_listener::DispatchPcntlSignalListener =>
            |_| Ok(subscriber(crate::event_listener::DispatchPcntlSignalListener::new()));
    }
    add(registry, WorkerRestarter::CLASS, new_worker_restarter);
}

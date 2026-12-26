//! Port of Symfony\Component\EventDispatcher\EventDispatcherInterface.php
//! and EventSubscriberInterface.php.
//!
//! Mutators return `Result` because ImmutableEventDispatcher.php throws from
//! them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher EventDispatcherInterface.php EventSubscriberInterface.php

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface as ContractsEventDispatcherInterface;

use crate::event_dispatcher::EventDispatcher;
use crate::listener::{Callable, Listener};
use crate::listener_introspection_interface::ListenerIntrospectionInterface;

/// The PHP exception a dispatcher throws when it refuses a change: a
/// `\LogicException`, or its subclass `\BadMethodCallException` from an
/// unmodifiable dispatcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicException {
    /// The PHP class.
    pub class: &'static str,
    pub message: Cow<'static, str>,
}

impl LogicException {
    /// `new \BadMethodCallException($message)`.
    pub const fn bad_method_call(message: &'static str) -> Self {
        Self {
            class: "BadMethodCallException",
            message: Cow::Borrowed(message),
        }
    }
}

impl fmt::Display for LogicException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LogicException {}

/// The central point of the event listener system: listeners are
/// registered on the dispatcher and events are dispatched through it.
pub trait EventDispatcherInterface:
    ContractsEventDispatcherInterface + ListenerIntrospectionInterface
{
    /// Adds an event listener. The higher the priority, the earlier the
    /// listener is triggered (0 by default in PHP).
    fn add_listener(
        &self,
        event_name: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<(), LogicException>;

    /// Adds a listener for each event the subscriber names.
    fn add_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) -> Result<(), LogicException>;

    fn remove_listener(&self, event_name: &str, listener: &Listener) -> Result<(), LogicException>;

    fn remove_subscriber(
        &self,
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> Result<(), LogicException>;

    /// PHP's `$dispatcher instanceof EventDispatcher`, which
    /// `TraceableEventDispatcher` checks before reading the listener table.
    /// (It excludes a `ScopedEventDispatcher`, which answers `None`.)
    fn as_event_dispatcher(&self) -> Option<&EventDispatcher> {
        None
    }
}

/// A shared dispatcher behaves as the dispatcher it holds.
impl<T: EventDispatcherInterface + ?Sized> EventDispatcherInterface for Arc<T> {
    fn add_listener(
        &self,
        event_name: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<(), LogicException> {
        (**self).add_listener(event_name, listener, priority)
    }

    fn add_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) -> Result<(), LogicException> {
        (**self).add_subscriber(subscriber)
    }

    fn remove_listener(&self, event_name: &str, listener: &Listener) -> Result<(), LogicException> {
        (**self).remove_listener(event_name, listener)
    }

    fn remove_subscriber(
        &self,
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> Result<(), LogicException> {
        (**self).remove_subscriber(subscriber)
    }

    fn as_event_dispatcher(&self) -> Option<&EventDispatcher> {
        (**self).as_event_dispatcher()
    }
}

/// One value of `getSubscribedEvents()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subscription {
    /// `'methodName'`; priority 0.
    Method(&'static str),
    /// `['methodName', $priority]`; `['methodName']` has priority 0.
    Prioritized(&'static str, i64),
    /// `[['methodName1', $priority], ['methodName2']]`.
    Methods(Vec<(&'static str, i64)>),
    /// `['method' => 'methodName', 'priority' => ..., 'before' => ...,
    /// 'after' => ...]`.
    Keyed(SubscribedMethod),
    /// `[['method' => 'methodName1', ...], ['method' => 'methodName2']]`.
    KeyedMethods(Vec<SubscribedMethod>),
}

/// One listener of `getSubscribedEvents()` in its keyed form.
///
/// `before` and `after` name the listeners this one runs before or after
/// (service ids, classes or `service::method`). They only apply to a
/// subscriber registered as a service, whose class metadata
/// `RegisterListenersPass` reads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubscribedMethod {
    pub method: &'static str,
    /// `None` when not declared: 0, unless `before` or `after` decide it.
    pub priority: Option<i64>,
    pub before: Vec<&'static str>,
    pub after: Vec<&'static str>,
}

/// An object that names the events it listens to.
///
/// PHP's `getSubscribedEvents()` is static and is read at compile time; it
/// must not depend on run-time state. Entries keep their order, as a PHP
/// array does.
pub trait EventSubscriber: Callable {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)>;
}

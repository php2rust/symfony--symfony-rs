//! Port of Symfony\Contracts\EventDispatcher\ListenerIntrospectionInterface.php:
//! which listeners are registered for an event, and in which order they run.
//!
//! The interface is part of the contracts package; it is here because its
//! [`Listener`] is this crate's. PHP's `getListeners(?string $eventName)`
//! returns two shapes; it is split into `get_listeners(name)` and
//! `get_all_listeners()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher-contracts ListenerIntrospectionInterface.php

use std::sync::Arc;

use crate::listener::Listener;

/// Tells which listeners are registered for an event, and in which order
/// they run.
pub trait ListenerIntrospectionInterface: Send + Sync {
    /// The listeners of one event, by descending priority.
    fn get_listeners(&self, event_name: &str) -> Vec<Listener>;

    /// `getListeners()` without a name: every event that has listeners,
    /// each sorted by descending priority.
    fn get_all_listeners(&self) -> Vec<(String, Vec<Listener>)>;

    /// The priority of a listener, or `None` if the event or the listener
    /// does not exist.
    fn get_listener_priority(&self, event_name: &str, listener: &Listener) -> Option<i64>;

    /// Whether an event (or, without a name, any event) has listeners.
    fn has_listeners(&self, event_name: Option<&str>) -> bool;
}

/// A shared dispatcher answers as the dispatcher it holds.
impl<T: ListenerIntrospectionInterface + ?Sized> ListenerIntrospectionInterface for Arc<T> {
    fn get_listeners(&self, event_name: &str) -> Vec<Listener> {
        (**self).get_listeners(event_name)
    }

    fn get_all_listeners(&self) -> Vec<(String, Vec<Listener>)> {
        (**self).get_all_listeners()
    }

    fn get_listener_priority(&self, event_name: &str, listener: &Listener) -> Option<i64> {
        (**self).get_listener_priority(event_name, listener)
    }

    fn has_listeners(&self, event_name: Option<&str>) -> bool {
        (**self).has_listeners(event_name)
    }
}

//! Port of Symfony\Component\EventDispatcher\ScopedEventDispatcher.php:
//! adds listeners to those of another dispatcher, without mutating it.
//!
//! The PHP class extends `EventDispatcher`; here it holds one for the
//! merged events, and hands itself to the listeners it calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher ScopedEventDispatcher.php

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface as ContractsEventDispatcherInterface, EventObject, Throwable,
};

use crate::event_dispatcher::{EventDispatcher, call_listeners};
use crate::interface::{EventDispatcherInterface, EventSubscriber, LogicException};
use crate::listener::Listener;
use crate::listener_introspection_interface::ListenerIntrospectionInterface;

/// Adds listeners to those of another dispatcher, without mutating it.
///
/// Use it to give a listener the lifetime of a scope, a console command or
/// a test case for example, when the dispatcher it has to run on is a
/// shared one.
///
/// The listeners of the wrapped dispatcher are copied over when a listener
/// is added or removed for the same event, so that the two sets interleave
/// by priority. An event no listener was added or removed for here is
/// dispatched by the wrapped dispatcher itself.
pub struct ScopedEventDispatcher<D> {
    dispatcher: D,
    merged: Mutex<HashSet<String>>,
    /// The parent class's listeners: those of the merged events.
    own: EventDispatcher,
}

impl<D: ContractsEventDispatcherInterface + ListenerIntrospectionInterface>
    ScopedEventDispatcher<D>
{
    pub fn new(dispatcher: D) -> Self {
        Self {
            dispatcher,
            merged: Mutex::default(),
            own: EventDispatcher::new(),
        }
    }

    fn merged(&self) -> MutexGuard<'_, HashSet<String>> {
        // Nothing panics while this lock is held.
        self.merged.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_merged(&self, event_name: &str) -> bool {
        self.merged().contains(event_name)
    }

    fn merge(&self, event_name: &str) -> Result<(), LogicException> {
        if !self.merged().insert(event_name.to_owned()) {
            return Ok(());
        }
        let mut priority = i64::MAX;
        for listener in self.dispatcher.get_listeners(event_name) {
            // Capping keeps the order of the wrapped dispatcher when a
            // listener was added twice with different priorities
            priority = priority.min(
                self.dispatcher
                    .get_listener_priority(event_name, &listener)
                    .unwrap_or(0),
            );
            self.own.add_listener(event_name, listener, priority)?;
        }
        Ok(())
    }

    /// `array_diff_key($this->dispatcher->getListeners(), $this->merged)`.
    fn unmerged_listeners(&self) -> Vec<(String, Vec<Listener>)> {
        let mut listeners = self.dispatcher.get_all_listeners();
        let merged = self.merged();
        listeners.retain(|(name, _)| !merged.contains(name));
        listeners
    }
}

impl<D: ContractsEventDispatcherInterface + ListenerIntrospectionInterface>
    ContractsEventDispatcherInterface for ScopedEventDispatcher<D>
{
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        let class = event.class();
        let event_name = event_name.unwrap_or(class);
        if !self.is_merged(event_name) {
            return self.dispatcher.dispatch(event, Some(event_name));
        }
        call_listeners(&self.own.get_listeners(event_name), event_name, event, self)
    }
}

impl<D: ContractsEventDispatcherInterface + ListenerIntrospectionInterface>
    ListenerIntrospectionInterface for ScopedEventDispatcher<D>
{
    fn get_listeners(&self, event_name: &str) -> Vec<Listener> {
        if self.is_merged(event_name) {
            self.own.get_listeners(event_name)
        } else {
            self.dispatcher.get_listeners(event_name)
        }
    }

    fn get_all_listeners(&self) -> Vec<(String, Vec<Listener>)> {
        let mut listeners = self.own.get_all_listeners();
        listeners.extend(self.unmerged_listeners());
        listeners
    }

    fn get_listener_priority(&self, event_name: &str, listener: &Listener) -> Option<i64> {
        if self.is_merged(event_name) {
            self.own.get_listener_priority(event_name, listener)
        } else {
            self.dispatcher.get_listener_priority(event_name, listener)
        }
    }

    fn has_listeners(&self, event_name: Option<&str>) -> bool {
        match event_name {
            Some(name) if self.is_merged(name) => self.own.has_listeners(event_name),
            Some(_) => self.dispatcher.has_listeners(event_name),
            None if self.own.has_listeners(None) => true,
            None if self.merged().is_empty() => self.dispatcher.has_listeners(None),
            None => !self.unmerged_listeners().is_empty(),
        }
    }
}

impl<D: ContractsEventDispatcherInterface + ListenerIntrospectionInterface> EventDispatcherInterface
    for ScopedEventDispatcher<D>
{
    fn add_listener(
        &self,
        event_name: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<(), LogicException> {
        self.merge(event_name)?;
        self.own.add_listener(event_name, listener, priority)
    }

    fn add_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) -> Result<(), LogicException> {
        for (name, listener, priority) in EventDispatcher::subscriptions(&subscriber) {
            self.add_listener(name, listener, priority?)?;
        }
        Ok(())
    }

    fn remove_listener(&self, event_name: &str, listener: &Listener) -> Result<(), LogicException> {
        self.merge(event_name)?;
        self.own.remove_listener(event_name, listener)
    }

    fn remove_subscriber(
        &self,
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> Result<(), LogicException> {
        for (name, listener, _) in EventDispatcher::subscriptions(subscriber) {
            self.remove_listener(name, &listener)?;
        }
        Ok(())
    }
}

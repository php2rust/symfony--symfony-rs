//! Port of Symfony\Component\EventDispatcher\CompiledEventDispatcher.php:
//! dispatches events to listeners a container described at compile time.
//!
//! The listeners are data, sorted once, and a dispatch runs them without
//! the table lock, a sort or a copy of the listener list (each stored
//! listener is still read through its own slot). Anything but dispatching
//! or `hasListeners()` "thaws" them into a plain [`EventDispatcher`] that
//! every later call goes through.
//!
//! PHP's class takes a map of service ids and methods and a service
//! locator: [`ListenerMap::from_services`]. A program that has no
//! container makes the map with [`ListenerMap::add_listener`].
//!
//! [`ListenerPipeline`] is the seam for generated code: [`ListenerMap`]
//! runs the sorted table; code generated for a closed set of listeners can
//! run them by direct calls instead, keeping a [`ListenerMap`] for the
//! thaw.
//!
//! The thawed dispatcher shares each stored listener with the compiled
//! table, so a service fetched by either is the same object in both, as
//! with PHP's `$this->services`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher CompiledEventDispatcher.php

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use symfony_deprecation_contracts::trigger_deprecation;
use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface as ContractsEventDispatcherInterface, EventObject, Throwable,
};

use crate::event_dispatcher::{EventDispatcher, Slot, resolve};
use crate::interface::{EventDispatcherInterface, EventSubscriber, LogicException};
use crate::listener::{Listener, Object};
use crate::listener_introspection_interface::ListenerIntrospectionInterface;

/// How a compiled dispatcher runs listeners until it thaws.
pub trait ListenerPipeline: Send + Sync {
    /// `hasListeners($eventName)`: whether the event (or, without a name,
    /// any event) has a listener.
    fn has_listeners(&self, event_name: Option<&str>) -> bool;

    /// Calls the listeners of `event_name` by descending priority, with
    /// `dispatcher` as their third argument, stopping before the next one
    /// once propagation is stopped. A listener's throwable ends the
    /// dispatch.
    fn dispatch(
        &self,
        event_name: &str,
        event: &mut dyn EventObject,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable>;

    /// A plain dispatcher with the same listeners.
    fn thaw(&self) -> EventDispatcher;

    /// Releases the services the listeners fetched: the next use fetches
    /// them again.
    fn shutdown(&self) {}
}

struct CompiledListener {
    /// As given: a lazy listener stays lazy here.
    listener: Listener,
    priority: i64,
    /// The listener that runs, resolved by its first call. Shared with the
    /// thawed dispatcher.
    slot: Slot,
}

struct CompiledEvent {
    name: String,
    /// In the order they run: by descending priority, then as registered.
    listeners: Vec<CompiledListener>,
}

/// `array<string, array<int, list<array{0: string, 1: string}>>>`: the
/// listener id and method by event name, then by priority in the order they
/// must run in.
pub type ServiceListeners = Vec<(String, Vec<(i64, Vec<(String, &'static str)>)>)>;

/// The listener table, built before the dispatcher is shared.
#[derive(Default)]
pub struct ListenerMap {
    /// Events in first-added order.
    events: Vec<CompiledEvent>,
    index: HashMap<String, usize>,
    /// `$this->services`.
    services: Arc<Mutex<HashMap<String, Object>>>,
}

impl ListenerMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// The listeners `listeners` names, each service fetched once from
    /// `locator` when one of its listeners is about to run.
    pub fn from_services(
        listeners: ServiceListeners,
        locator: impl Fn(&str) -> Object + Send + Sync + 'static,
    ) -> Self {
        let mut map = Self::new();
        let locator = Arc::new(locator);
        for (event_name, by_priority) in listeners {
            for (priority, services) in by_priority {
                for (id, method) in services {
                    let (services, locator) = (Arc::clone(&map.services), Arc::clone(&locator));
                    let service = move || {
                        if let Some(service) = lock(&services).get(&id) {
                            return Arc::clone(service);
                        }
                        // No lock held: the service may use this dispatcher.
                        let service = locator(&id);
                        Arc::clone(lock(&services).entry(id.clone()).or_insert(service))
                    };
                    map.add_listener(&event_name, Listener::lazy(service, method), priority);
                }
            }
        }
        map
    }

    /// Adds a listener after those of the same priority.
    pub fn add_listener(&mut self, event_name: &str, listener: Listener, priority: i64) {
        let index = if let Some(&index) = self.index.get(event_name) {
            index
        } else {
            self.events.push(CompiledEvent {
                name: event_name.to_owned(),
                listeners: Vec::new(),
            });
            self.index
                .insert(event_name.to_owned(), self.events.len() - 1);
            self.events.len() - 1
        };
        let listeners = &mut self.events[index].listeners;
        listeners.push(CompiledListener {
            slot: Arc::new(Mutex::new(listener.clone())),
            listener,
            priority,
        });
        // Stable: equal priorities keep their registration order.
        listeners.sort_by_key(|listener| Reverse(listener.priority));
    }

    /// `addSubscriber($subscriber)`.
    ///
    /// # Errors
    ///
    /// See [`EventDispatcherInterface::add_subscriber`].
    pub fn add_subscriber(
        &mut self,
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> Result<(), LogicException> {
        for (name, listener, priority) in EventDispatcher::subscriptions(subscriber) {
            self.add_listener(name, listener, priority?);
        }
        Ok(())
    }
}

impl ListenerPipeline for ListenerMap {
    fn has_listeners(&self, event_name: Option<&str>) -> bool {
        match event_name {
            Some(name) => self.index.contains_key(name),
            None => !self.events.is_empty(),
        }
    }

    fn dispatch(
        &self,
        event_name: &str,
        event: &mut dyn EventObject,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        let Some(&index) = self.index.get(event_name) else {
            return Ok(());
        };
        for listener in &self.events[index].listeners {
            if event.is_propagation_stopped() {
                break;
            }
            resolve(&listener.slot).call(event, event_name, dispatcher)?;
        }
        Ok(())
    }

    fn thaw(&self) -> EventDispatcher {
        let dispatcher = EventDispatcher::new();
        for event in &self.events {
            for listener in &event.listeners {
                dispatcher.add_slot(&event.name, listener.slot.clone(), listener.priority);
            }
        }
        dispatcher
    }

    fn shutdown(&self) {
        // Dropped with no lock held: a service may use this dispatcher.
        let services = std::mem::take(&mut *lock(&self.services));
        for listener in self.events.iter().flat_map(|event| &event.listeners) {
            let released = std::mem::replace(&mut *lock(&listener.slot), listener.listener.clone());
            drop(released);
        }
        drop(services);
    }
}

/// The compiled dispatcher: `pipeline` until something but a dispatch or
/// `hasListeners()` reaches it, then the plain dispatcher it thaws into.
pub struct CompiledEventDispatcher<P: ListenerPipeline = ListenerMap> {
    pipeline: P,
    thawed: RwLock<Option<Arc<EventDispatcher>>>,
}

impl CompiledEventDispatcher {
    /// `CompiledEventDispatcher::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\EventDispatcher\\CompiledEventDispatcher";
}

/// `ScopedEventDispatcher::class`.
const SCOPED_EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\ScopedEventDispatcher";

impl<P: ListenerPipeline> CompiledEventDispatcher<P> {
    pub fn new(pipeline: P) -> Self {
        Self {
            pipeline,
            thawed: RwLock::default(),
        }
    }

    /// Whether the listeners have moved to a plain dispatcher.
    pub fn is_thawed(&self) -> bool {
        self.dispatcher().is_some()
    }

    /// Releases the listeners. If the dispatcher is used afterwards, it
    /// fetches the listeners again from the locator, and those added or
    /// removed at run time are forgotten.
    pub fn shutdown(&self) {
        let thawed = self
            .thawed
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.pipeline.shutdown();
        drop(thawed);
    }

    /// `$this->dispatcher`.
    fn dispatcher(&self) -> Option<Arc<EventDispatcher>> {
        self.thawed
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `$this->dispatcher ?? $this->thaw()`.
    fn thawed(&self) -> Arc<EventDispatcher> {
        if let Some(dispatcher) = self.dispatcher() {
            return dispatcher;
        }
        Arc::clone(
            self.thawed
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_with(|| Arc::new(self.pipeline.thaw())),
        )
    }
}

/// The deprecation of a method that changes the listeners; `instead` is the
/// part of the message before the wrapping dispatcher.
fn deprecated(method: &str, instead: &str) {
    trigger_deprecation(
        b"symfony/event-dispatcher",
        b"8.2",
        format!(
            "Calling \"{}::{method}()\" is deprecated, {instead} to a \"{SCOPED_EVENT_DISPATCHER}\" wrapping this one instead.",
            CompiledEventDispatcher::CLASS
        )
        .as_bytes(),
    );
}

impl From<ListenerMap> for CompiledEventDispatcher {
    fn from(map: ListenerMap) -> Self {
        Self::new(map)
    }
}

impl<P: ListenerPipeline> ContractsEventDispatcherInterface for CompiledEventDispatcher<P> {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        if let Some(dispatcher) = self.dispatcher() {
            return dispatcher.dispatch(event, event_name);
        }
        let class = event.class();
        let name = event_name.unwrap_or(class);
        self.pipeline.dispatch(name, event, self)
    }
}

/// The methods that change the listeners are deprecated since Symfony 8.2:
/// declare the listener in the container or add it to a
/// [`ScopedEventDispatcher`](crate::ScopedEventDispatcher) instead.
impl<P: ListenerPipeline> EventDispatcherInterface for CompiledEventDispatcher<P> {
    fn add_listener(
        &self,
        event_name: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<(), LogicException> {
        deprecated(
            "addListener",
            "declare the listener in the container or add it",
        );
        self.thawed().add_listener(event_name, listener, priority)
    }

    fn add_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) -> Result<(), LogicException> {
        deprecated(
            "addSubscriber",
            "declare the subscriber in the container or add it",
        );
        self.thawed().add_subscriber(subscriber)
    }

    fn remove_listener(&self, event_name: &str, listener: &Listener) -> Result<(), LogicException> {
        deprecated("removeListener", "add the listener");
        self.thawed().remove_listener(event_name, listener)
    }

    fn remove_subscriber(
        &self,
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> Result<(), LogicException> {
        deprecated("removeSubscriber", "add the subscriber");
        self.thawed().remove_subscriber(subscriber)
    }
}

impl<P: ListenerPipeline> ListenerIntrospectionInterface for CompiledEventDispatcher<P> {
    fn get_listeners(&self, event_name: &str) -> Vec<Listener> {
        self.thawed().get_listeners(event_name)
    }

    fn get_all_listeners(&self) -> Vec<(String, Vec<Listener>)> {
        self.thawed().get_all_listeners()
    }

    fn get_listener_priority(&self, event_name: &str, listener: &Listener) -> Option<i64> {
        self.thawed().get_listener_priority(event_name, listener)
    }

    fn has_listeners(&self, event_name: Option<&str>) -> bool {
        match self.dispatcher() {
            Some(dispatcher) => dispatcher.has_listeners(event_name),
            None => self.pipeline.has_listeners(event_name),
        }
    }
}

/// No code panics while holding these locks, so poisoning carries no broken
/// invariant.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

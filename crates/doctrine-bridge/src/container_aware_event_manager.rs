//! Port of Symfony\Bridge\Doctrine\ContainerAwareEventManager: an event
//! manager whose listeners may be service ids, loaded from the container
//! when an event needs them.
//!
//! Rust differences:
//! - The container is a [`ListenerLocator`] (`$container->get($id)` for
//!   a listener service).
//! - All methods take `&self` (state behind a lock), so a listener
//!   service that is being built may add listeners to the manager, as
//!   upstream allows. The lock is free while a listener service is built
//!   and while listeners run.
//! - `getMethod()`: Rust listeners have no `method_exists()`. A listener
//!   is called with the event name; when it has no such method (it
//!   returns [`undefined_method()`]) and it is invokable, it is called
//!   with `__invoke`, which is what upstream picks in that case.
//! - What upstream throws from `getListeners()`, `hasListeners()`,
//!   `addEventListener()`... comes back from the `try_*` methods; the
//!   `doctrine/event-manager` traits have no error there, so their
//!   implementations keep the error and the next `dispatchEvent()` throws
//!   it. Until then `hasListeners()` is `true`, so that code which asks it
//!   first (the ORM) does dispatch.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge ContainerAwareEventManager.php

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_event_manager::{
    EmptyEventArgs, EventArgs, EventDispatcher, EventListener, EventListenerIntrospector,
    EventListenerRegistry, EventManagerInterface, EventSubscriber, EventSubscriberRegistry,
    ListenerError, ListenerId, Listeners, undefined_method,
};

/// `$container->get($id)` for a listener service.
pub type ListenerLocator =
    Arc<dyn Fn(&str) -> Result<Arc<dyn EventListener>, ListenerError> + Send + Sync>;

/// A listener: a service id (`string`) or an object.
#[derive(Clone)]
pub enum ListenerRef {
    /// The id of a listener service, loaded when an event needs it.
    Service(String),
    /// A listener object.
    Object(Arc<dyn EventListener>),
}

impl fmt::Debug for ListenerRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Service(id) => f.debug_tuple("Service").field(id).finish(),
            Self::Object(listener) => f.debug_tuple("Object").field(&listener.class()).finish(),
        }
    }
}

/// An entry of the constructor's `$listeners`.
#[derive(Clone, Debug)]
pub enum InitialListener {
    /// `[$events, $listener]`.
    Listener(Vec<String>, ListenerRef),
    /// Any other entry (a Doctrine subscriber): its debug type, or the
    /// string itself; refused on first use.
    Other(String),
}

/// `getHash($listener)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum ListenerHash {
    /// `'_service_'.$listener`.
    Service(String),
    /// `spl_object_id($listener)`.
    Object(ListenerId),
}

impl ListenerHash {
    fn of(listener: &ListenerRef) -> Self {
        match listener {
            ListenerRef::Service(id) => Self::Service(id.clone()),
            ListenerRef::Object(object) => Self::Object(ListenerId::of(object)),
        }
    }
}

/// The listeners of one event, in order.
type EventListeners = Vec<(ListenerHash, ListenerRef)>;

#[derive(Default)]
struct State {
    /// `$listeners`: by event, in the order events were first added.
    listeners: Vec<(String, EventListeners)>,
    /// The constructor's `$listeners`, until `initializeSubscribers()`.
    initial: Vec<InitialListener>,
    initialized: HashSet<String>,
    initialized_subscribers: bool,
    initialized_hash_mapping: HashMap<String, HashMap<ListenerHash, ListenerHash>>,
    /// `$removedListeners`: by event, the objects to leave out when the
    /// listener services are built.
    removed_listeners: HashMap<String, Vec<Weak<dyn EventListener>>>,
    /// The error a trait method could not return, for the next dispatch.
    pending: Option<ListenerError>,
}

impl State {
    fn event(&self, event: &str) -> Option<&EventListeners> {
        self.listeners
            .iter()
            .find(|(name, _)| name == event)
            .map(|(_, listeners)| listeners)
    }

    fn event_mut(&mut self, event: &str) -> Option<&mut EventListeners> {
        self.listeners
            .iter_mut()
            .find(|(name, _)| name == event)
            .map(|(_, listeners)| listeners)
    }

    /// `$this->listeners[$event]`, created when missing.
    fn event_entry(&mut self, event: &str) -> &mut EventListeners {
        let index = if let Some(index) = self.listeners.iter().position(|(name, _)| name == event) {
            index
        } else {
            self.listeners.push((event.to_owned(), Vec::new()));
            self.listeners.len() - 1
        };
        &mut self.listeners[index].1
    }

    /// `isset($removedListeners[$listener])`.
    fn is_removed(&self, event: &str, listener: &Arc<dyn EventListener>) -> bool {
        let id = ListenerId::of(listener);
        self.removed_listeners.get(event).is_some_and(|removed| {
            removed
                .iter()
                .filter_map(Weak::upgrade)
                .any(|removed| ListenerId::of(&removed) == id)
        })
    }
}

/// `class ContainerAwareEventManager extends EventManager`.
pub struct ContainerAwareEventManager {
    container: ListenerLocator,
    state: Mutex<State>,
}

impl fmt::Debug for ContainerAwareEventManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContainerAwareEventManager")
            .finish_non_exhaustive()
    }
}

/// The value of a poisoned lock: the state stays usable after a panic
/// in another thread, as PHP has no such poisoning.
fn unpoison<T>(error: PoisonError<T>) -> T {
    error.into_inner()
}

/// `$listener->{$method}($eventArgs)` with the method upstream's
/// `getMethod()` picks.
fn call(
    listener: &dyn EventListener,
    event_name: &str,
    event_args: &dyn EventArgs,
) -> Result<(), ListenerError> {
    match listener.call(event_name, event_args) {
        Err(error)
            if listener.is_invokable() && is_undefined_method(&*error, listener, event_name) =>
        {
            listener.call("__invoke", event_args)
        }
        result => result,
    }
}

/// Whether `error` is PHP's "Call to undefined method" for `event_name`.
fn is_undefined_method(
    error: &(dyn std::error::Error + Send + Sync + 'static),
    listener: &dyn EventListener,
    event_name: &str,
) -> bool {
    let expected = undefined_method(listener.class(), event_name);
    match (
        error.downcast_ref::<Thrown>(),
        expected.downcast_ref::<Thrown>(),
    ) {
        (Some(error), Some(expected)) => {
            error.class == expected.class && error.message == expected.message
        }
        _ => false,
    }
}

impl ContainerAwareEventManager {
    /// `ContainerAwareEventManager::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\ContainerAwareEventManager";

    /// `new ContainerAwareEventManager($container, $listeners)`.
    pub fn new(container: ListenerLocator, listeners: Vec<InitialListener>) -> Self {
        Self {
            container,
            state: Mutex::new(State {
                initial: listeners,
                ..State::default()
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(unpoison)
    }

    /// `dispatchEvent($eventName, $eventArgs)`.
    pub fn try_dispatch_event(
        &self,
        event_name: &str,
        event_args: Option<&dyn EventArgs>,
    ) -> Result<(), ListenerError> {
        let pending = self.lock().pending.take();
        if let Some(error) = pending {
            return Err(error);
        }
        self.initialize_subscribers()?;
        if self.lock().event(event_name).is_none() {
            return Ok(());
        }

        let empty;
        let event_args = if let Some(event_args) = event_args {
            event_args
        } else {
            empty = EmptyEventArgs::get_empty_instance();
            &*empty
        };

        if !self.lock().initialized.contains(event_name) {
            self.initialize_listeners(event_name)?;
        }

        let listeners = self.lock().event(event_name).cloned().unwrap_or_default();
        for (_, listener) in listeners {
            if let ListenerRef::Object(listener) = listener {
                call(&*listener, event_name, event_args)?;
            }
        }
        Ok(())
    }

    /// `getListeners($event)`.
    pub fn try_get_listeners(&self, event: &str) -> Result<Listeners, ListenerError> {
        self.initialize_subscribers()?;
        if !self.lock().initialized.contains(event) {
            self.initialize_listeners(event)?;
        }

        Ok(Self::objects(self.lock().event(event)))
    }

    /// `getAllListeners()`.
    pub fn try_get_all_listeners(&self) -> Result<Vec<(String, Listeners)>, ListenerError> {
        self.initialize_subscribers()?;

        let events: Vec<String> = self
            .lock()
            .listeners
            .iter()
            .map(|(e, _)| e.clone())
            .collect();
        for event in events {
            if !self.lock().initialized.contains(&event) {
                self.initialize_listeners(&event)?;
            }
        }

        Ok(self
            .lock()
            .listeners
            .iter()
            .map(|(event, listeners)| (event.clone(), Self::objects(Some(listeners))))
            .collect())
    }

    /// `hasListeners($event)`.
    pub fn try_has_listeners(&self, event: &str) -> Result<bool, ListenerError> {
        self.initialize_subscribers()?;

        Ok(self.lock().event(event).is_some_and(|l| !l.is_empty()))
    }

    /// `addEventListener($events, $listener)`.
    pub fn try_add_event_listener(
        &self,
        events: &[&str],
        listener: &ListenerRef,
    ) -> Result<(), ListenerError> {
        self.initialize_subscribers()?;

        let hash = ListenerHash::of(listener);
        let mut state = self.lock();
        for &event in events {
            // Overrides listener if a previous one was associated already
            // Prevents duplicate listeners on same event (same instance only)
            let listeners = state.event_entry(event);
            match listeners.iter_mut().find(|(h, _)| *h == hash) {
                Some(entry) => entry.1 = listener.clone(),
                None => listeners.push((hash.clone(), listener.clone())),
            }

            if matches!(listener, ListenerRef::Service(_)) {
                state.initialized.remove(event);
                if let Some(mapping) = state.initialized_hash_mapping.get_mut(event) {
                    mapping.remove(&hash);
                }
            }
        }
        Ok(())
    }

    /// `removeEventListener($events, $listener)`.
    pub fn try_remove_event_listener(
        &self,
        events: &[&str],
        listener: &ListenerRef,
    ) -> Result<(), ListenerError> {
        self.initialize_subscribers()?;

        let hash = ListenerHash::of(listener);
        let mut state = self.lock();
        for &event in events {
            let mut event_hash = hash.clone();

            if let Some(initialized_hash) = state
                .initialized_hash_mapping
                .get_mut(event)
                .and_then(|mapping| mapping.remove(&event_hash))
            {
                event_hash = initialized_hash;
            } else if let ListenerRef::Object(object) = listener
                && state
                    .event(event)
                    .is_some_and(|l| !l.iter().any(|(h, _)| *h == event_hash))
                && !state.initialized.contains(event)
            {
                // The listener might be one of the services that are not initialized yet,
                // which are stored under the hash of their service id. Defer the removal
                // to the moment they are instantiated anyway.
                state
                    .removed_listeners
                    .entry(event.to_owned())
                    .or_default()
                    .push(Arc::downgrade(object));
            }

            if let Some(listeners) = state.event_mut(event) {
                listeners.retain(|(h, _)| *h != event_hash);
            }
        }
        Ok(())
    }

    /// `addEventSubscriber($subscriber)`.
    pub fn try_add_event_subscriber(
        &self,
        subscriber: Arc<dyn EventSubscriber>,
    ) -> Result<(), ListenerError> {
        self.initialize_subscribers()?;

        let events = subscriber.get_subscribed_events();
        let events: Vec<&str> = events.iter().map(String::as_str).collect();
        self.try_add_event_listener(&events, &ListenerRef::Object(subscriber))
    }

    /// `removeEventSubscriber($subscriber)`.
    pub fn try_remove_event_subscriber(
        &self,
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> Result<(), ListenerError> {
        self.initialize_subscribers()?;

        let events = subscriber.get_subscribed_events();
        let events: Vec<&str> = events.iter().map(String::as_str).collect();
        let listener: Arc<dyn EventListener> = subscriber.clone();
        self.try_remove_event_listener(&events, &ListenerRef::Object(listener))
    }

    /// The result of a trait method that cannot return its error: the next
    /// dispatch throws it.
    fn keep_error<T: Default>(&self, result: Result<T, ListenerError>) -> T {
        result.unwrap_or_else(|error| {
            self.lock().pending.get_or_insert(error);
            T::default()
        })
    }

    /// The listener objects of an initialized event.
    fn objects(listeners: Option<&EventListeners>) -> Listeners {
        listeners
            .into_iter()
            .flatten()
            .filter_map(|(_, listener)| match listener {
                ListenerRef::Object(object) => Some((ListenerId::of(object), object.clone())),
                ListenerRef::Service(_) => None,
            })
            .collect()
    }

    /// `initializeListeners($eventName)`.
    fn initialize_listeners(&self, event_name: &str) -> Result<(), ListenerError> {
        loop {
            let current = {
                let mut state = self.lock();
                state.initialized.insert(event_name.to_owned());
                state.event(event_name).cloned().unwrap_or_default()
            };

            // We'll refill the whole array in order to keep the same order
            let mut listeners: EventListeners = Vec::new();
            for (hash, listener) in current {
                {
                    let mut state = self.lock();
                    let Some(event_listeners) = state.event_mut(event_name) else {
                        continue;
                    };
                    let Some(index) = event_listeners.iter().position(|(h, _)| *h == hash) else {
                        // removed while another listener service was being built
                        continue;
                    };
                    event_listeners.remove(index);
                }

                match listener {
                    ListenerRef::Service(id) => {
                        let listener = match (self.container)(&id) {
                            Ok(listener) => listener,
                            Err(error) => {
                                listeners.push((hash, ListenerRef::Service(id)));
                                let mut state = self.lock();
                                state.initialized.remove(event_name);
                                let left = std::mem::take(state.event_entry(event_name));
                                for (hash, listener) in left {
                                    if !listeners.iter().any(|(h, _)| *h == hash) {
                                        listeners.push((hash, listener));
                                    }
                                }
                                *state.event_entry(event_name) = listeners;
                                return Err(error);
                            }
                        };
                        let new_hash = ListenerHash::Object(ListenerId::of(&listener));

                        let mut state = self.lock();
                        if state.is_removed(event_name, &listener) {
                            continue;
                        }
                        state
                            .initialized_hash_mapping
                            .entry(event_name.to_owned())
                            .or_default()
                            .insert(hash, new_hash.clone());
                        drop(state);

                        match listeners.iter_mut().find(|(h, _)| *h == new_hash) {
                            Some(entry) => entry.1 = ListenerRef::Object(listener),
                            None => listeners.push((new_hash, ListenerRef::Object(listener))),
                        }
                    }
                    object @ ListenerRef::Object(_) => {
                        match listeners.iter_mut().find(|(h, _)| *h == hash) {
                            Some(entry) => entry.1 = object,
                            None => listeners.push((hash, object)),
                        }
                    }
                }
            }

            // Building a listener service can add listeners for the same event.
            // What is left in $this->listeners[$eventName] is what it added.
            let mut state = self.lock();
            let added = std::mem::take(state.event_entry(event_name));
            for (hash, listener) in added {
                if !listeners.iter().any(|(h, _)| *h == hash) {
                    listeners.push((hash, listener));
                }
            }
            *state.event_entry(event_name) = listeners;
            if state.initialized.contains(event_name) {
                state.removed_listeners.remove(event_name);
                return Ok(());
            }
        }
    }

    /// `initializeSubscribers()`.
    fn initialize_subscribers(&self) -> Result<(), ListenerError> {
        let listeners = {
            let mut state = self.lock();
            if state.initialized_subscribers {
                return Ok(());
            }
            state.initialized_subscribers = true;
            std::mem::take(&mut state.initial)
        };
        for listener in listeners {
            match listener {
                InitialListener::Listener(events, listener) => {
                    let events: Vec<&str> = events.iter().map(String::as_str).collect();
                    self.try_add_event_listener(&events, &listener)?;
                }
                InitialListener::Other(debug_type) => {
                    return Err(Box::new(Thrown::new(
                        "InvalidArgumentException",
                        format!(
                            "Using Doctrine subscriber \"{debug_type}\" is not allowed. Register it as a listener instead, using e.g. the #[AsDoctrineListener] or #[AsDocumentListener] attribute."
                        ),
                        0,
                    )));
                }
            }
        }
        Ok(())
    }
}

impl EventDispatcher for ContainerAwareEventManager {
    fn dispatch_event(
        &self,
        event_name: &str,
        event_args: Option<&dyn EventArgs>,
    ) -> Result<(), ListenerError> {
        self.try_dispatch_event(event_name, event_args)
    }
}

impl EventListenerIntrospector for ContainerAwareEventManager {
    fn get_listeners(&self, event: &str) -> Listeners {
        self.keep_error(self.try_get_listeners(event))
    }

    fn get_all_listeners(&self) -> Vec<(String, Listeners)> {
        self.keep_error(self.try_get_all_listeners())
    }

    fn has_listeners(&self, event: &str) -> bool {
        let has_listeners = self.keep_error(self.try_has_listeners(event));
        has_listeners || self.lock().pending.is_some()
    }
}

impl EventListenerRegistry for ContainerAwareEventManager {
    fn add_event_listener(&self, events: &[&str], listener: Arc<dyn EventListener>) {
        self.keep_error(self.try_add_event_listener(events, &ListenerRef::Object(listener)));
    }

    fn remove_event_listener(&self, events: &[&str], listener: &Arc<dyn EventListener>) {
        let listener = ListenerRef::Object(listener.clone());
        self.keep_error(self.try_remove_event_listener(events, &listener));
    }
}

impl EventSubscriberRegistry for ContainerAwareEventManager {
    fn add_event_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) {
        self.keep_error(self.try_add_event_subscriber(subscriber));
    }

    fn remove_event_subscriber(&self, subscriber: &Arc<dyn EventSubscriber>) {
        self.keep_error(self.try_remove_event_subscriber(subscriber));
    }
}

impl EventManagerInterface for ContainerAwareEventManager {}

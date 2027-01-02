//! Port of Symfony\Component\EventDispatcher\EventDispatcher.php.
//!
//! The PHP state is kept as PHP holds it, because its order is observable:
//! - `$this->listeners[$eventName][$priority][]`: events in first-added
//!   order; priority buckets in insertion order until a sort `krsort()`s
//!   them in place, which is the order `getListenerPriority()` scans;
//! - `$this->sorted`: per-event results whose key order (first sorted,
//!   kept on re-sorting) is the event order of `getListeners()`;
//! - `$this->optimized`: per-event dispatch lists of the base class;
//! - `$this->removedListeners`: the `[$object, 'method']` listeners removed
//!   while the event had lazy listeners. Comparing would create those
//!   services, so the removal waits until they are created.
//!
//! A stored listener is shared with the lists built from it, like PHP's
//! by-reference loops, so resolving a lazy listener anywhere updates it
//! everywhere. No lock is held while a listener or a factory runs: both may
//! call back into the dispatcher, as in PHP. A dispatch calls the listeners
//! of the moment it started (checked in the oracle: a listener added during
//! a dispatch runs from the next one; one removed during it still runs).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher EventDispatcher.php

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface as ContractsEventDispatcherInterface, EventObject, Throwable,
};

use crate::interface::{
    EventDispatcherInterface, EventSubscriber, LogicException, SubscribedMethod, Subscription,
};
use crate::listener::{Callable, Listener, Object, same};
use crate::listener_introspection_interface::ListenerIntrospectionInterface;

/// A stored listener, shared by reference with every list built from it.
pub(crate) type Slot = Arc<Mutex<Listener>>;

struct EventListeners {
    name: String,
    /// Priority buckets in PHP array order.
    buckets: Vec<(i64, Vec<Slot>)>,
    /// Changes whenever PHP would unset `$this->sorted[$eventName]`, which
    /// is how `sortListeners()` notices a factory that added listeners.
    generation: u64,
}

#[derive(Default)]
struct State {
    listeners: Vec<EventListeners>,
    index: HashMap<String, usize>,
    sorted: HashMap<String, (u64, Vec<Listener>)>,
    next_sorted: u64,
    optimized: HashMap<String, Arc<[Slot]>>,
    removed: HashMap<String, RemovedListeners>,
}

/// `\WeakMap<object, array<string, bool>>`: removed objects and methods.
#[derive(Default)]
struct RemovedListeners(Vec<(Weak<dyn Callable>, &'static str)>);

impl RemovedListeners {
    fn add(&mut self, object: &Object, method: &'static str) {
        self.0.retain(|(removed, _)| removed.strong_count() > 0);
        if !self.contains(object, method) {
            self.0.push((Arc::downgrade(object), method));
        }
    }

    fn contains(&self, object: &Object, method: &str) -> bool {
        self.0.iter().any(|(removed, m)| {
            *m == method
                && removed
                    .upgrade()
                    .is_some_and(|removed| same(&removed, object))
        })
    }
}

impl State {
    fn event(&self, name: &str) -> Option<&EventListeners> {
        self.index.get(name).map(|&i| &self.listeners[i])
    }

    fn event_mut(&mut self, name: &str) -> Option<&mut EventListeners> {
        self.index.get(name).map(|&i| &mut self.listeners[i])
    }

    /// `empty($this->listeners[$eventName])`.
    fn is_empty(&self, name: &str) -> bool {
        self.event(name)
            .is_none_or(|event| event.buckets.is_empty())
    }

    /// `krsort($this->listeners[$eventName])`, stable, in place; then the
    /// listeners in that order.
    fn krsort(&mut self, name: &str) -> Vec<Slot> {
        let Some(event) = self.event_mut(name) else {
            return Vec::new();
        };
        event
            .buckets
            .sort_by_key(|(priority, _)| Reverse(*priority));
        event
            .buckets
            .iter()
            .flat_map(|(_, slots)| slots.iter().cloned())
            .collect()
    }

    /// Unsets the listeners `remove` chooses, and the priorities left
    /// empty; tells whether there was one.
    fn remove_slots(&mut self, name: &str, mut remove: impl FnMut(&Slot) -> bool) -> bool {
        let Some(event) = self.event_mut(name) else {
            return false;
        };
        let mut removed = false;
        for (_, slots) in &mut event.buckets {
            slots.retain(|slot| {
                let remove = remove(slot);
                removed |= remove;
                !remove
            });
        }
        event.buckets.retain(|(_, slots)| !slots.is_empty());
        removed
    }

    /// `unset($this->sorted[$eventName], $this->optimized[$eventName])`.
    fn invalidate(&mut self, name: &str) {
        self.sorted.remove(name);
        self.optimized.remove(name);
        if let Some(event) = self.event_mut(name) {
            event.generation += 1;
        }
    }
}

/// What a PHP subclass changes by overriding `callListeners()`.
///
/// A dispatcher built with one takes the base class's unoptimized path,
/// exactly as any PHP subclass does (`__CLASS__ !== static::class`): lazy
/// listeners are resolved when the listeners are sorted, not when first
/// called.
pub trait CallListeners: Send + Sync {
    fn call_listeners(
        &self,
        listeners: &[Listener],
        event_name: &str,
        event: &mut dyn EventObject,
        dispatcher: &EventDispatcher,
    ) -> Result<(), Throwable> {
        call_listeners(listeners, event_name, event, dispatcher)
    }
}

/// `EventDispatcher::callListeners()`: stops before the next listener once
/// propagation is stopped; a listener's exception ends the dispatch.
pub fn call_listeners(
    listeners: &[Listener],
    event_name: &str,
    event: &mut dyn EventObject,
    dispatcher: &dyn EventDispatcherInterface,
) -> Result<(), Throwable> {
    for listener in listeners {
        if event.is_propagation_stopped() {
            break;
        }
        listener.call(event, event_name, dispatcher)?;
    }
    Ok(())
}

/// The event dispatcher. Safe to share between threads; PHP's semantics
/// hold for each thread's own sequence of calls.
#[derive(Default)]
pub struct EventDispatcher {
    state: Mutex<State>,
    /// `None` is PHP's base class, which dispatches optimized lists.
    subclass: Option<Box<dyn CallListeners>>,
}

impl EventDispatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// The dispatcher as a PHP subclass that overrides `callListeners()`.
    pub fn with_call_listeners(call_listeners: impl CallListeners + 'static) -> Self {
        Self {
            state: Mutex::default(),
            subclass: Some(Box::new(call_listeners)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// The private `$listeners` table, which `TraceableEventDispatcher` reads
    /// by reflection: events in first-added order (events without
    /// listeners left out), priority buckets in their current order, lazy
    /// listeners as stored (unresolved unless something resolved them).
    pub fn get_listeners_with_priority(&self) -> Vec<(String, Vec<(Listener, i64)>)> {
        let slots: Vec<(String, Vec<(Slot, i64)>)> = {
            let state = self.lock();
            state
                .listeners
                .iter()
                .filter(|event| !event.buckets.is_empty())
                .map(|event| {
                    let slots = event
                        .buckets
                        .iter()
                        .flat_map(|(priority, slots)| slots.iter().map(|s| (s.clone(), *priority)))
                        .collect();
                    (event.name.clone(), slots)
                })
                .collect()
        };
        slots
            .into_iter()
            .map(|(name, slots)| {
                let listeners = slots
                    .into_iter()
                    .map(|(slot, priority)| (lock(&slot).clone(), priority))
                    .collect();
                (name, listeners)
            })
            .collect()
    }

    /// `sortListeners()`: resolve lazy listeners in priority order, drop
    /// those whose removal waited for that, and start again if creating
    /// them added or removed listeners of this event.
    fn sort_listeners(&self, name: &str) -> Vec<Listener> {
        let removed = self.lock().removed.remove(name).unwrap_or_default();
        loop {
            let (slots, generation) = {
                let mut state = self.lock();
                let slots = state.krsort(name);
                (slots, state.event(name).map(|event| event.generation))
            };
            let mut sorted = Vec::with_capacity(slots.len());
            for slot in &slots {
                let lazy = matches!(*lock(slot), Listener::Lazy(..));
                let listener = resolve(slot);
                if lazy
                    && let Listener::Method(object, method) = &listener
                    && removed.contains(object, method)
                {
                    self.lock().remove_slots(name, |s| Arc::ptr_eq(s, slot));
                    continue;
                }
                sorted.push(listener);
            }
            let mut state = self.lock();
            if state.event(name).map(|event| event.generation) != generation {
                continue;
            }
            let next = state.next_sorted;
            if let Some(entry) = state.sorted.get_mut(name) {
                // Assigning an existing PHP array key keeps its position.
                entry.1.clone_from(&sorted);
            } else {
                state.next_sorted += 1;
                state.sorted.insert(name.to_owned(), (next, sorted.clone()));
            }
            return sorted;
        }
    }

    /// Applies the removals that wait for the event's lazy listeners, if
    /// there are some.
    fn apply_removals(&self, name: &str) {
        if self.lock().removed.contains_key(name) {
            self.sort_listeners(name);
        }
    }

    /// `optimizeListeners()`: the dispatch list, lazy entries unresolved.
    fn optimized(&self, name: &str) -> Arc<[Slot]> {
        {
            let state = self.lock();
            if let Some(slots) = state.optimized.get(name) {
                return slots.clone();
            }
            if state.is_empty(name) {
                return Arc::new([]);
            }
        }
        self.apply_removals(name);
        let mut state = self.lock();
        let slots: Arc<[Slot]> = state.krsort(name).into();
        state.optimized.insert(name.to_owned(), slots.clone());
        slots
    }

    /// `addListener()` with a slot another table shares: a compiled
    /// dispatcher's thaw, so that resolving a lazy listener in either
    /// updates both, as PHP's references do.
    pub(crate) fn add_slot(&self, event_name: &str, slot: Slot, priority: i64) {
        let mut state = self.lock();
        let index = if let Some(&index) = state.index.get(event_name) {
            index
        } else {
            let index = state.listeners.len();
            state.listeners.push(EventListeners {
                name: event_name.to_owned(),
                buckets: Vec::new(),
                generation: 0,
            });
            state.index.insert(event_name.to_owned(), index);
            index
        };
        let buckets = &mut state.listeners[index].buckets;
        match buckets.iter_mut().find(|(p, _)| *p == priority) {
            Some((_, slots)) => slots.push(slot),
            None => buckets.push((priority, vec![slot])),
        }
        state.invalidate(event_name);
    }

    /// The listeners `addSubscriber()` adds. A listener without a priority
    /// gives the error of `getDefaultPriority()` when it declares `before`
    /// or `after`, which the dispatcher would otherwise ignore.
    pub(crate) fn subscriptions(
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> impl Iterator<Item = (&'static str, Listener, Result<i64, LogicException>)> {
        let object: Object = subscriber.clone();
        subscriber
            .subscribed_events()
            .into_iter()
            .flat_map(move |(name, subscription)| {
                let prioritized = |(method, priority)| SubscribedMethod {
                    method,
                    priority: Some(priority),
                    ..SubscribedMethod::default()
                };
                let methods = match subscription {
                    Subscription::Method(method) => vec![prioritized((method, 0))],
                    Subscription::Prioritized(method, priority) => {
                        vec![prioritized((method, priority))]
                    }
                    Subscription::Methods(methods) => {
                        methods.into_iter().map(prioritized).collect()
                    }
                    Subscription::Keyed(method) => vec![method],
                    Subscription::KeyedMethods(methods) => methods,
                };
                let object = object.clone();
                methods.into_iter().map(move |subscribed| {
                    let priority = priority(&object, name, &subscribed);
                    (
                        name,
                        Listener::Method(object.clone(), subscribed.method),
                        priority,
                    )
                })
            })
    }
}

/// The message of `getDefaultPriority()`.
pub(crate) fn order_without_priority(class: &str, event_name: &str) -> String {
    format!(
        "The \"before\"/\"after\" keys of \"{class}::getSubscribedEvents()\" for event \"{event_name}\" need a \"priority\" when the subscriber is added with \"addSubscriber()\": they only apply to subscribers registered as services."
    )
}

/// `$params['priority'] ?? self::getDefaultPriority($subscriber,
/// $eventName, $params)`.
fn priority(
    subscriber: &Object,
    event_name: &str,
    params: &SubscribedMethod,
) -> Result<i64, LogicException> {
    match params.priority {
        Some(priority) => Ok(priority),
        None if params.before.is_empty() && params.after.is_empty() => Ok(0),
        None => Err(LogicException {
            class: "LogicException",
            message: order_without_priority(subscriber.class(), event_name).into(),
        }),
    }
}

impl ContractsEventDispatcherInterface for EventDispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        let class = event.class();
        let name = event_name.unwrap_or(class);
        if let Some(subclass) = &self.subclass {
            let listeners = self.get_listeners(name);
            if listeners.is_empty() {
                return Ok(());
            }
            return subclass.call_listeners(&listeners, name, event, self);
        }
        for slot in self.optimized(name).iter() {
            if event.is_propagation_stopped() {
                break;
            }
            resolve(slot).call(event, name, self)?;
        }
        Ok(())
    }
}

impl EventDispatcherInterface for EventDispatcher {
    fn add_listener(
        &self,
        event_name: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<(), LogicException> {
        self.add_slot(event_name, Arc::new(Mutex::new(listener)), priority);
        Ok(())
    }

    fn add_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) -> Result<(), LogicException> {
        for (name, listener, priority) in Self::subscriptions(&subscriber) {
            self.add_listener(name, listener, priority?)?;
        }
        Ok(())
    }

    fn remove_listener(&self, event_name: &str, listener: &Listener) -> Result<(), LogicException> {
        if self.lock().is_empty(event_name) {
            return Ok(());
        }
        let listener = listener.resolve().unwrap_or_else(|| listener.clone());
        let mut state = self.lock();
        let mut lazy = false;
        let found = state.remove_slots(event_name, |slot| {
            let current = lock(slot);
            if matches!(*current, Listener::Lazy(..)) {
                // Comparing would create the listener, defer instead
                lazy = true;
                return false;
            }
            current.matches(&listener)
        });
        if found {
            state.invalidate(event_name);
        }
        if lazy && let Listener::Method(object, method) = &listener {
            // The listener might be one of the services that are not created
            // yet: remove it at the moment they are created anyway.
            state
                .removed
                .entry(event_name.to_owned())
                .or_default()
                .add(object, method);
        }
        Ok(())
    }

    fn remove_subscriber(
        &self,
        subscriber: &Arc<dyn EventSubscriber>,
    ) -> Result<(), LogicException> {
        for (name, listener, _) in Self::subscriptions(subscriber) {
            self.remove_listener(name, &listener)?;
        }
        Ok(())
    }

    fn as_event_dispatcher(&self) -> Option<&EventDispatcher> {
        Some(self)
    }
}

impl ListenerIntrospectionInterface for EventDispatcher {
    fn get_listeners(&self, event_name: &str) -> Vec<Listener> {
        {
            let state = self.lock();
            if state.is_empty(event_name) {
                return Vec::new();
            }
            if let Some((_, sorted)) = state.sorted.get(event_name) {
                return sorted.clone();
            }
        }
        self.sort_listeners(event_name)
    }

    fn get_all_listeners(&self) -> Vec<(String, Vec<Listener>)> {
        let unsorted: Vec<String> = {
            let state = self.lock();
            state
                .listeners
                .iter()
                .filter(|event| !state.sorted.contains_key(&event.name))
                .map(|event| event.name.clone())
                .collect()
        };
        for name in unsorted {
            if !self.lock().sorted.contains_key(&name) {
                self.sort_listeners(&name);
            }
        }
        let state = self.lock();
        let mut all: Vec<(u64, String, Vec<Listener>)> = state
            .sorted
            .iter()
            .filter(|(_, (_, listeners))| !listeners.is_empty())
            .map(|(name, (order, listeners))| (*order, name.clone(), listeners.clone()))
            .collect();
        all.sort_by_key(|(order, _, _)| *order);
        all.into_iter()
            .map(|(_, name, listeners)| (name, listeners))
            .collect()
    }

    fn get_listener_priority(&self, event_name: &str, listener: &Listener) -> Option<i64> {
        if self.lock().is_empty(event_name) {
            return None;
        }
        self.apply_removals(event_name);
        let listener = listener.resolve().unwrap_or_else(|| listener.clone());
        let is_array = matches!(listener, Listener::Method(..));
        let buckets = self.lock().event(event_name)?.buckets.clone();
        for (priority, slots) in buckets {
            for slot in slots {
                // Lazy listeners are arrays, they can never match a
                // non-array listener
                let value = if is_array {
                    resolve(&slot)
                } else {
                    lock(&slot).clone()
                };
                if value.matches(&listener) {
                    return Some(priority);
                }
            }
        }
        None
    }

    fn has_listeners(&self, event_name: Option<&str>) -> bool {
        if let Some(name) = event_name {
            if self.lock().is_empty(name) {
                return false;
            }
            self.apply_removals(name);
            return !self.lock().is_empty(name);
        }
        let names: Vec<String> = {
            let state = self.lock();
            state.listeners.iter().map(|e| e.name.clone()).collect()
        };
        names.iter().any(|name| self.has_listeners(Some(name)))
    }
}

/// `$listener[0] = $listener[0](); $listener[1] ??= '__invoke';` through
/// the reference PHP holds. The factory runs with no lock held.
pub(crate) fn resolve(slot: &Slot) -> Listener {
    let current = lock(slot).clone();
    let Some(resolved) = current.resolve() else {
        return current;
    };
    let mut stored = lock(slot);
    if stored.identical(&current) {
        *stored = resolved.clone();
        resolved
    } else {
        // Another thread resolved it first; keep one object, as PHP does.
        stored.clone()
    }
}

/// No code panics while holding these locks, so poisoning carries no
/// broken invariant; recover the guard rather than fail every later call.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

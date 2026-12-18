//! The event dispatcher of a TUI: Symfony's `EventDispatcher` for
//! listeners that hold widgets.
//!
//! Upstream builds a `Symfony\Component\EventDispatcher\EventDispatcher`.
//! Its port, `symfony-event-dispatcher`, is thread-safe: its listeners
//! must be `Send + Sync`, and a TUI listener holds widgets, which are
//! `Rc`s, as PHP objects are shared. This dispatcher keeps its order: by
//! priority, higher first, then in the order added; a listener that stops
//! the propagation stops the dispatch.
//!
//! Upstream: none
#![expect(
    clippy::disallowed_types,
    reason = "a listener is shared with the dispatch that runs it, so it can add listeners"
)]

use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;
use symfony_event_dispatcher_contracts::EventObject;

use super::EventClass;

/// A listener: `callable(object $event)`.
type Listener = Rc<dyn Fn(&mut dyn EventObject)>;

/// `EventDispatcher`, for a TUI.
#[derive(Default)]
pub struct EventDispatcher {
    /// The listeners by event name, then by priority, in the order added.
    listeners: RefCell<IndexMap<String, Vec<(i64, Listener)>>>,
}

impl EventDispatcher {
    /// `new EventDispatcher()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `addListener($eventName, $listener, $priority)`: the higher the
    /// priority, the earlier the listener runs.
    pub fn add_listener(
        &self,
        event_name: impl Into<String>,
        listener: impl Fn(&mut dyn EventObject) + 'static,
        priority: i64,
    ) {
        self.listeners
            .borrow_mut()
            .entry(event_name.into())
            .or_default()
            .push((priority, Rc::new(listener)));
    }

    /// A listener of the event class `E`, whose type it takes.
    pub fn listen<E: EventClass>(&self, listener: impl Fn(&mut E) + 'static, priority: i64) {
        self.add_listener(
            E::CLASS,
            move |event: &mut dyn EventObject| {
                if let Some(event) = event.downcast_mut::<E>() {
                    listener(event);
                }
            },
            priority,
        );
    }

    /// `hasListeners($eventName)`.
    #[must_use]
    pub fn has_listeners(&self, event_name: &str) -> bool {
        self.listeners
            .borrow()
            .get(event_name)
            .is_some_and(|listeners| !listeners.is_empty())
    }

    /// `dispatch($event)`: the event's listeners, until one stops the
    /// propagation. The event's class is its name.
    pub fn dispatch(&self, event: &mut dyn EventObject) {
        let mut listeners = self
            .listeners
            .borrow()
            .get(event.class())
            .cloned()
            .unwrap_or_default();
        // A stable sort: the same priority keeps the order added.
        listeners.sort_by_key(|&(priority, _)| std::cmp::Reverse(priority));

        for (_, listener) in listeners {
            if event.is_propagation_stopped() {
                break;
            }
            listener(event);
        }
    }
}

//! `Symfony\Component\Tui\Event\AbstractEvent`: the base of the widget
//! events, which carry the widget that dispatched them.
//!
//! Upstream: symfony/tui Event/AbstractEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::widget::WidgetRef;

/// An event class: an [`EventObject`] whose PHP class name is known
/// without an instance, so that a listener's argument type names the
/// event it listens to (upstream reads the type hint by reflection).
pub trait EventClass: EventObject {
    /// The PHP class name.
    const CLASS: &'static str;
}

/// `AbstractEvent`: the state of a widget event, held by each event type.
#[derive(Clone)]
pub struct AbstractEvent {
    event: Event,
    target: WidgetRef,
}

impl AbstractEvent {
    /// `parent::__construct($target)`.
    #[must_use]
    pub fn new(target: WidgetRef) -> Self {
        Self {
            event: Event::new(),
            target,
        }
    }

    /// `getTarget()`.
    #[must_use]
    pub const fn get_target(&self) -> &WidgetRef {
        &self.target
    }

    /// `isPropagationStopped()`.
    #[must_use]
    pub fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }

    /// Stops the propagation of the event to further event listeners.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }
}

/// Implement [`EventObject`] and [`EventClass`] for a widget event that
/// holds its [`AbstractEvent`] in a `base` field, with the accessors of
/// the base class.
macro_rules! widget_event {
    ($type:ty, $class:literal) => {
        impl $type {
            /// `getTarget()`.
            #[must_use]
            pub const fn get_target(&self) -> &$crate::widget::WidgetRef {
                self.base.get_target()
            }

            /// `isPropagationStopped()`.
            #[must_use]
            pub fn is_propagation_stopped(&self) -> bool {
                self.base.is_propagation_stopped()
            }

            /// Stops the propagation of the event to further event listeners.
            pub fn stop_propagation(&mut self) {
                self.base.stop_propagation();
            }
        }

        impl symfony_event_dispatcher_contracts::EventObject for $type {
            fn class(&self) -> &'static str {
                $class
            }

            fn is_propagation_stopped(&self) -> bool {
                self.base.is_propagation_stopped()
            }
        }

        impl $crate::event::EventClass for $type {
            const CLASS: &'static str = $class;
        }
    };
}

pub(crate) use widget_event;

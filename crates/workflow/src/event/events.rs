//! Port of the workflow event classes that carry a context: `LeaveEvent`,
//! `TransitionEvent`, `EnterEvent`, `EnteredEvent`, `CompletedEvent` and
//! `AnnounceEvent` (each `final`, extending `Event`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Event/LeaveEvent.php Event/TransitionEvent.php Event/EnterEvent.php Event/EnteredEvent.php Event/CompletedEvent.php Event/AnnounceEvent.php

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray};
use symfony_event_dispatcher_contracts::EventObject;

use crate::event::workflow_event::{Event, compute_name};
use crate::exception::Result;
use crate::marking::Marking;
use crate::transition::Transition;
use crate::workflow_interface::WorkflowInterface;

macro_rules! context_event {
    ($(#[$doc:meta])* $name:ident, $class:literal, $event:literal $(,)?) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name(Event);

        impl $name {
            pub const CLASS: &'static str = $class;

            /// `new X($subject, $marking, $transition, $workflow,
            /// $context)`.
            pub fn new(
                subject: Object,
                marking: Marking,
                transition: Option<Arc<Transition>>,
                workflow: Option<Arc<dyn WorkflowInterface>>,
                context: PhpArray,
            ) -> Self {
                Self(Event::new(subject, marking, transition, workflow).with_context(context))
            }

            /// The static `getName($workflowName, $name)` of
            /// `EventNameTrait`.
            pub fn get_name(workflow_name: Option<&str>, name: Option<&str>) -> Result<String> {
                compute_name($event, workflow_name, name)
            }

            /// The base event.
            pub fn into_event(self) -> Event {
                self.0
            }
        }

        impl Deref for $name {
            type Target = Event;

            fn deref(&self) -> &Event {
                &self.0
            }
        }

        impl DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Event {
                &mut self.0
            }
        }

        impl EventObject for $name {
            fn class(&self) -> &'static str {
                Self::CLASS
            }

            fn is_propagation_stopped(&self) -> bool {
                self.0.is_propagation_stopped()
            }
        }
    };
}

context_event!(
    /// `LeaveEvent`; its name argument is a place.
    LeaveEvent,
    "Symfony\\Component\\Workflow\\Event\\LeaveEvent",
    "leave",
);
context_event!(
    /// `TransitionEvent`; its name argument is a transition.
    TransitionEvent,
    "Symfony\\Component\\Workflow\\Event\\TransitionEvent",
    "transition",
);
context_event!(
    /// `EnterEvent`; its name argument is a place.
    EnterEvent,
    "Symfony\\Component\\Workflow\\Event\\EnterEvent",
    "enter",
);
context_event!(
    /// `EnteredEvent`; its name argument is a place.
    EnteredEvent,
    "Symfony\\Component\\Workflow\\Event\\EnteredEvent",
    "entered",
);
context_event!(
    /// `CompletedEvent`; its name argument is a transition.
    CompletedEvent,
    "Symfony\\Component\\Workflow\\Event\\CompletedEvent",
    "completed",
);
context_event!(
    /// `AnnounceEvent`; its name argument is a transition.
    AnnounceEvent,
    "Symfony\\Component\\Workflow\\Event\\AnnounceEvent",
    "announce",
);

impl TransitionEvent {
    /// `setContext($context)`.
    pub fn set_context(&mut self, context: PhpArray) {
        self.0.context = context;
    }
}

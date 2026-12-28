//! Port of Symfony\Component\Workflow\Event\Event.php, with
//! HasContextTrait.php and EventNameTrait.php.
//!
//! An event holds a copy of the marking as it is when the event is made:
//! the workflow changes its own marking only between events, so a
//! listener sees what PHP's shared `Marking` object holds at that time.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Event/Event.php Event/HasContextTrait.php Event/EventNameTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use symfony_event_dispatcher_contracts::{Event as BaseEvent, EventObject};

use crate::event::events::{
    AnnounceEvent, CompletedEvent, EnterEvent, EnteredEvent, LeaveEvent, TransitionEvent,
};
use crate::event::guard_event::GuardEvent;
use crate::exception::{Error, Result};
use crate::marking::Marking;
use crate::metadata::MetadataSubject;
use crate::transition::Transition;
use crate::workflow_interface::WorkflowInterface;

/// `Symfony\Component\Workflow\Event\Event`.
#[derive(Clone)]
pub struct Event {
    base: BaseEvent,
    subject: Object,
    marking: Marking,
    transition: Option<Arc<Transition>>,
    workflow: Option<Arc<dyn WorkflowInterface>>,
    pub(crate) context: PhpArray,
}

impl Event {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Event\\Event";

    /// `new Event($subject, $marking, $transition, $workflow)`.
    pub fn new(
        subject: Object,
        marking: Marking,
        transition: Option<Arc<Transition>>,
        workflow: Option<Arc<dyn WorkflowInterface>>,
    ) -> Self {
        Self {
            base: BaseEvent::new(),
            subject,
            marking,
            transition,
            workflow,
            context: PhpArray::new(),
        }
    }

    pub(crate) fn with_context(mut self, context: PhpArray) -> Self {
        self.context = context;
        self
    }

    /// `getMarking()`.
    pub fn get_marking(&self) -> &Marking {
        &self.marking
    }

    /// `getSubject()`.
    pub fn get_subject(&self) -> &Object {
        &self.subject
    }

    /// `getTransition()`.
    pub fn get_transition(&self) -> Option<&Arc<Transition>> {
        self.transition.as_ref()
    }

    /// The workflow the event came from.
    pub fn workflow(&self) -> Option<&Arc<dyn WorkflowInterface>> {
        self.workflow.as_ref()
    }

    /// `getWorkflowName()`. PHP fails on an event made without a
    /// workflow; here that is an empty name.
    pub fn get_workflow_name(&self) -> &str {
        self.workflow.as_ref().map_or("", |w| w.get_name())
    }

    /// `getMetadata($key, $subject)`.
    pub fn get_metadata(&self, key: &str, subject: MetadataSubject<'_>) -> Value {
        self.workflow.as_ref().map_or(Value::Null, |w| {
            w.get_metadata_store().get_metadata(key, subject)
        })
    }

    /// `getContext()` (`HasContextTrait`).
    pub fn get_context(&self) -> &PhpArray {
        &self.context
    }

    pub fn is_propagation_stopped(&self) -> bool {
        self.base.is_propagation_stopped()
    }

    pub fn stop_propagation(&mut self) {
        self.base.stop_propagation();
    }
}

impl EventObject for Event {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.base.is_propagation_stopped()
    }
}

/// `computeName()` of `EventNameTrait`, for the event named `event`
/// (`guard`, `leave`...).
pub(crate) fn compute_name(
    event: &str,
    workflow_name: Option<&str>,
    transition_or_place: Option<&str>,
) -> Result<String> {
    match (workflow_name, transition_or_place) {
        (None, Some(_)) => Err(Error::spl_invalid_argument("Missing workflow name.")),
        (None, None) => Ok(format!("workflow.{event}")),
        (Some(workflow), None) => Ok(format!("workflow.{workflow}.{event}")),
        (Some(workflow), Some(name)) => Ok(format!("workflow.{workflow}.{event}.{name}")),
    }
}

/// The workflow event a listener gets (`function (Event $event)`), of any
/// of the event classes.
pub fn workflow_event(event: &dyn EventObject) -> Option<&Event> {
    if let Some(event) = event.downcast_ref::<Event>() {
        return Some(event);
    }
    if let Some(event) = event.downcast_ref::<GuardEvent>() {
        return Some(event);
    }
    macro_rules! each {
        ($($ty:ty),*) => {
            $(if let Some(event) = event.downcast_ref::<$ty>() {
                return Some(event);
            })*
        };
    }
    each!(
        LeaveEvent,
        TransitionEvent,
        EnterEvent,
        EnteredEvent,
        CompletedEvent,
        AnnounceEvent
    );
    None
}

/// [`workflow_event`], mutable.
pub fn workflow_event_mut(event: &mut dyn EventObject) -> Option<&mut Event> {
    let class = event.class();
    macro_rules! each {
        ($($ty:ty),*) => {
            $(if class == <$ty>::CLASS {
                return event.downcast_mut::<$ty>().map(|e| &mut **e);
            })*
        };
    }
    if class == Event::CLASS {
        return event.downcast_mut::<Event>();
    }
    each!(
        GuardEvent,
        LeaveEvent,
        TransitionEvent,
        EnterEvent,
        EnteredEvent,
        CompletedEvent,
        AnnounceEvent
    );
    None
}

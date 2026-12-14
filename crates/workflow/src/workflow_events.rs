//! Port of Symfony\Component\Workflow\WorkflowEvents.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow WorkflowEvents.php

use crate::event::{
    AnnounceEvent, CompletedEvent, EnterEvent, EnteredEvent, GuardEvent, LeaveEvent,
    TransitionEvent,
};
use crate::workflow::Workflow;

/// The event names (`final class WorkflowEvents`).
pub struct WorkflowEvents;

impl WorkflowEvents {
    pub const GUARD: &'static str = "workflow.guard";
    pub const LEAVE: &'static str = "workflow.leave";
    pub const TRANSITION: &'static str = "workflow.transition";
    pub const ENTER: &'static str = "workflow.enter";
    pub const ENTERED: &'static str = "workflow.entered";
    pub const COMPLETED: &'static str = "workflow.completed";
    pub const ANNOUNCE: &'static str = "workflow.announce";

    /// `ALIASES`: event class => event name.
    pub const ALIASES: [(&'static str, &'static str); 7] = [
        (GuardEvent::CLASS, Self::GUARD),
        (LeaveEvent::CLASS, Self::LEAVE),
        (TransitionEvent::CLASS, Self::TRANSITION),
        (EnterEvent::CLASS, Self::ENTER),
        (EnteredEvent::CLASS, Self::ENTERED),
        (CompletedEvent::CLASS, Self::COMPLETED),
        (AnnounceEvent::CLASS, Self::ANNOUNCE),
    ];

    /// `Workflow::DISABLE_EVENTS_MAPPING[$eventName]`.
    pub(crate) fn disable_context_key(event_name: &str) -> Option<&'static str> {
        Some(match event_name {
            Self::LEAVE => Workflow::DISABLE_LEAVE_EVENT,
            Self::TRANSITION => Workflow::DISABLE_TRANSITION_EVENT,
            Self::ENTER => Workflow::DISABLE_ENTER_EVENT,
            Self::ENTERED => Workflow::DISABLE_ENTERED_EVENT,
            Self::COMPLETED => Workflow::DISABLE_COMPLETED_EVENT,
            Self::ANNOUNCE => Workflow::DISABLE_ANNOUNCE_EVENT,
            _ => return None,
        })
    }
}

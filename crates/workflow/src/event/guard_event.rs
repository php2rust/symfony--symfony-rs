//! Port of Symfony\Component\Workflow\Event\GuardEvent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Event/GuardEvent.php

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
use symfony_event_dispatcher_contracts::EventObject;

use crate::event::workflow_event::{Event, compute_name};
use crate::exception::Result;
use crate::marking::Marking;
use crate::transition::Transition;
use crate::transition_blocker::TransitionBlocker;
use crate::transition_blocker_list::TransitionBlockerList;
use crate::workflow_interface::WorkflowInterface;

#[derive(Clone)]
pub struct GuardEvent {
    event: Event,
    blockers: TransitionBlockerList,
}

impl GuardEvent {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Event\\GuardEvent";

    /// `new GuardEvent($subject, $marking, $transition, $workflow)`.
    pub fn new(
        subject: Object,
        marking: Marking,
        transition: Arc<Transition>,
        workflow: Option<Arc<dyn WorkflowInterface>>,
    ) -> Self {
        Self {
            event: Event::new(subject, marking, Some(transition), workflow),
            blockers: TransitionBlockerList::default(),
        }
    }

    /// The static `getName($workflowName, $transitionName)`.
    pub fn get_name(workflow_name: Option<&str>, transition: Option<&str>) -> Result<String> {
        compute_name("guard", workflow_name, transition)
    }

    /// `getTransition()`: never null for a guard event.
    pub fn transition(&self) -> &Arc<Transition> {
        match self.event.get_transition() {
            Some(transition) => transition,
            None => unreachable!("a GuardEvent is made with a transition"),
        }
    }

    /// `isBlocked()`.
    pub fn is_blocked(&self) -> bool {
        !self.blockers.is_empty()
    }

    /// `setBlocked($blocked, $message)`. Without a message the blocker
    /// names no class (see [`GuardEvent::set_blocked_by`]).
    pub fn set_blocked(&mut self, blocked: bool, message: Option<&str>) {
        self.set_blocked_by(blocked, message, None);
    }

    /// `setBlocked($blocked, $message)` called from code of class
    /// `caller`, which PHP's message names when there is no message.
    pub fn set_blocked_by(&mut self, blocked: bool, message: Option<&str>, caller: Option<&str>) {
        if !blocked {
            self.blockers.clear();
            return;
        }
        self.blockers
            .add(TransitionBlocker::create_unknown(message, caller));
    }

    /// `getTransitionBlockerList()`.
    pub fn get_transition_blocker_list(&self) -> &TransitionBlockerList {
        &self.blockers
    }

    pub(crate) fn into_blocker_list(self) -> TransitionBlockerList {
        self.blockers
    }

    /// `addTransitionBlocker($blocker)`.
    pub fn add_transition_blocker(&mut self, blocker: TransitionBlocker) {
        self.blockers.add(blocker);
    }
}

impl Deref for GuardEvent {
    type Target = Event;

    fn deref(&self) -> &Event {
        &self.event
    }
}

impl DerefMut for GuardEvent {
    fn deref_mut(&mut self) -> &mut Event {
        &mut self.event
    }
}

impl EventObject for GuardEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}

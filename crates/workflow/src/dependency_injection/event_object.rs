//! The workflow events as PHP values, for a listener that is a PHP object:
//! `setBlocked()`, `addTransitionBlocker()`, `setContext()` and
//! `stopPropagation()` of the value change the event of the workflow.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_event_dispatcher::dependency_injection::CallWithValue;
use symfony_event_dispatcher_contracts::{Event as BaseEvent, EventObject, Throwable};

use super::services::text;
use super::workflow_object::metadata;
use crate::event::{Event, GuardEvent, TransitionEvent, workflow_event, workflow_event_mut};
use crate::php_object::{marking_value, transition_value};
use crate::transition_blocker::TransitionBlocker;

/// A workflow event, as the listener changes it.
#[derive(Clone)]
enum State {
    Guard(Box<GuardEvent>),
    Other(Box<Event>),
}

impl State {
    fn event(&self) -> &Event {
        match self {
            Self::Guard(event) => event,
            Self::Other(event) => event,
        }
    }

    fn event_mut(&mut self) -> &mut Event {
        match self {
            Self::Guard(event) => event,
            Self::Other(event) => event,
        }
    }
}

struct WorkflowEventObject {
    class: &'static str,
    state: Mutex<State>,
}

impl fmt::Debug for WorkflowEventObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("WorkflowEventObject")
            .field(&self.class)
            .finish()
    }
}

/// Calls the listener with the value of a workflow event.
pub(super) fn with_value(
    event: &mut dyn EventObject,
    call: &mut CallWithValue<'_>,
) -> Option<Result<(), Throwable>> {
    let class = event.class();
    let state = match event.downcast_ref::<GuardEvent>() {
        Some(guard) => State::Guard(Box::new(guard.clone())),
        None => State::Other(Box::new(workflow_event(event)?.clone())),
    };
    let value = Value::new_object(WorkflowEventObject {
        class,
        state: Mutex::new(state),
    });
    let result = call(&value);
    let object = value.as_object()?.downcast_ref::<WorkflowEventObject>()?;
    let changed = object.state().clone();
    match changed {
        State::Guard(changed) => *event.downcast_mut::<GuardEvent>()? = *changed,
        State::Other(changed) => *workflow_event_mut(event)? = *changed,
    }
    Some(result)
}

const METHODS: [&str; 8] = [
    "getMarking",
    "getSubject",
    "getTransition",
    "getWorkflowName",
    "getMetadata",
    "getContext",
    "isPropagationStopped",
    "stopPropagation",
];
const GUARD_METHODS: [&str; 4] = [
    "isBlocked",
    "setBlocked",
    "getTransitionBlockerList",
    "addTransitionBlocker",
];

impl WorkflowEventObject {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the class has a context (`HasContextTrait`).
    fn has_context(&self) -> bool {
        self.class != GuardEvent::CLASS && self.class != Event::CLASS
    }

    fn names(&self) -> impl Iterator<Item = &'static str> {
        let is_guard = self.class == GuardEvent::CLASS;
        let has_context = self.has_context();
        METHODS
            .into_iter()
            .filter(move |name| has_context || *name != "getContext")
            .chain(GUARD_METHODS.into_iter().filter(move |_| is_guard))
            .chain((self.class == TransitionEvent::CLASS).then_some("setContext"))
    }

    fn type_error(&self, method: &str, parameter: &str, expected: &str, given: &Value) -> Thrown {
        Thrown::new(
            "TypeError",
            format!(
                "{}::{method}(): Argument #1 (${parameter}) must be of type {expected}, {} given",
                self.class,
                given.debug_type()
            ),
            0,
        )
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let first = arguments.first().unwrap_or(&Value::Null);
        let second = arguments.get(1).unwrap_or(&Value::Null);
        let mut state = self.state();
        let event = state.event();
        Ok(match name {
            "getMarking" => marking_value(event.get_marking().clone()),
            "getSubject" => Value::Object(event.get_subject().clone()),
            "getTransition" => event.get_transition().map_or(Value::Null, transition_value),
            "getWorkflowName" => event.get_workflow_name().into(),
            "getMetadata" => match event.workflow() {
                Some(workflow) => {
                    metadata(workflow.get_metadata_store().as_ref(), &text(first), second)?
                }
                None => Value::Null,
            },
            "getContext" => event.get_context().clone().into(),
            "isPropagationStopped" => event.is_propagation_stopped().into(),
            "stopPropagation" => {
                state.event_mut().stop_propagation();
                Value::Null
            }
            "setContext" => {
                let Value::Array(context) = first else {
                    return Err(self.type_error(name, "context", "array", first));
                };
                state.event_mut().context = context.clone();
                Value::Null
            }
            _ => match &mut *state {
                State::Guard(event) => self.call_guard(event, name, first, second)?,
                State::Other(_) => Value::Null,
            },
        })
    }

    fn call_guard(
        &self,
        event: &mut GuardEvent,
        name: &str,
        first: &Value,
        second: &Value,
    ) -> Result<Value, Thrown> {
        match name {
            "isBlocked" => return Ok(event.is_blocked().into()),
            "getTransitionBlockerList" => {
                return Ok(Value::new_object(
                    event.get_transition_blocker_list().clone(),
                ));
            }
            "setBlocked" => {
                let message = (!second.is_null()).then(|| text(second));
                event.set_blocked(first.is_truthy(), message.as_deref());
            }
            _ => {
                let blocker = first
                    .as_object()
                    .and_then(|object| object.downcast_ref::<TransitionBlocker>())
                    .ok_or_else(|| {
                        self.type_error(name, "transitionBlocker", TransitionBlocker::CLASS, first)
                    })?;
                event.add_transition_blocker(blocker.clone());
            }
        }
        Ok(Value::Null)
    }
}

impl PhpObject for WorkflowEventObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            self.class,
            Event::CLASS,
            BaseEvent::CLASS,
            "Psr\\EventDispatcher\\StoppableEventInterface",
        ]
        .iter()
        .any(|known| known.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.names().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = self
            .names()
            .find(|known| known.eq_ignore_ascii_case(name))?;
        Some(self.call(name, arguments))
    }
}

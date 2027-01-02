//! Port of Symfony\Component\Workflow\Debug\TraceableWorkflow.php.
//!
//! A call records its arguments as PHP values (the subject, the
//! transition name, the context the inner workflow was given) and what
//! the inner workflow returned, or the class and message of what it
//! threw: the exception itself goes back to the caller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Debug/TraceableWorkflow.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use symfony_stopwatch::{Number, Stopwatch};

use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::marking::Marking;
use crate::marking_store::MarkingStoreInterface;
use crate::metadata::MetadataStoreInterface;
use crate::transition::Transition;
use crate::transition_blocker_list::TransitionBlockerList;
use crate::workflow_interface::WorkflowInterface;

/// What a call returned.
#[derive(Debug, Clone, PartialEq)]
pub enum CallReturn {
    Marking(Marking),
    Bool(bool),
    TransitionBlockerList(TransitionBlockerList),
    Transitions(Vec<Arc<Transition>>),
    Transition(Option<Arc<Transition>>),
}

/// What a call threw: its class and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallError {
    pub class: String,
    pub message: String,
}

/// One entry of `getCalls()`.
#[derive(Debug, Clone)]
pub struct Call {
    /// `'method'`.
    pub method: &'static str,
    /// `'duration'`: the duration of the event's last period, in milliseconds.
    pub duration: Number,
    /// `'args'`.
    pub args: Vec<Value>,
    /// `'previousMarking'`: for `apply`, the marking before the call.
    pub previous_marking: Option<Marking>,
    /// `'return'`, or `'exception'`.
    pub outcome: std::result::Result<CallReturn, CallError>,
}

/// `$this->disabled`: whether tracing is off for a call.
pub type Disabled = Arc<dyn Fn() -> bool + Send + Sync>;

/// `class TraceableWorkflow implements WorkflowInterface`.
pub struct TraceableWorkflow {
    workflow: Arc<dyn WorkflowInterface>,
    stopwatch: Arc<Stopwatch>,
    disabled: Option<Disabled>,
    calls: Mutex<Vec<Call>>,
}

impl std::fmt::Debug for TraceableWorkflow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TraceableWorkflow")
            .field("workflow", &self.workflow.get_name())
            .finish_non_exhaustive()
    }
}

impl TraceableWorkflow {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Debug\\TraceableWorkflow";

    /// `new TraceableWorkflow($workflow, $stopwatch, $disabled)`.
    pub fn new(
        workflow: Arc<dyn WorkflowInterface>,
        stopwatch: Arc<Stopwatch>,
        disabled: Option<Disabled>,
    ) -> Self {
        Self {
            workflow,
            stopwatch,
            disabled,
            calls: Mutex::new(Vec::new()),
        }
    }

    /// `getCalls()`.
    pub fn get_calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `getInner()`.
    pub fn get_inner(&self) -> &Arc<dyn WorkflowInterface> {
        &self.workflow
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// `callInner($method, $args)`.
    fn call_inner<T>(
        &self,
        method: &'static str,
        args: Vec<Value>,
        call: impl FnOnce(&dyn WorkflowInterface) -> Result<T>,
        record: impl FnOnce(&T) -> CallReturn,
    ) -> Result<T> {
        if self.disabled.as_ref().is_some_and(|disabled| disabled()) {
            return call(self.workflow.as_ref());
        }
        let s_method = format!("{}::{method}", self.workflow.class());
        self.stopwatch.start(&s_method, Some("workflow"));

        let previous_marking = if method == "apply" {
            match args.first() {
                Some(Value::Object(subject)) => {
                    let context = match args.get(2) {
                        Some(Value::Array(context)) => context.clone(),
                        _ => PhpArray::new(),
                    };
                    self.workflow.get_marking(subject, &context).ok()
                }
                _ => None,
            }
        } else {
            None
        };

        let result = call(self.workflow.as_ref());
        let duration = self
            .stopwatch
            .stop(&s_method)
            .map_err(|e| Error::thrown(Thrown::new("LogicException", e.to_string(), 0)))?
            .get_last_period()
            .map_or(Number::Int(0), |period| period.get_duration());
        let outcome = match &result {
            Ok(value) => Ok(record(value)),
            Err(error) => Err(CallError {
                class: error.class_name().to_owned(),
                message: error.message().to_owned(),
            }),
        };
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Call {
                method,
                duration,
                args,
                previous_marking,
                outcome,
            });
        result
    }
}

fn subject_value(subject: &Object) -> Value {
    Value::Object(subject.clone())
}

impl WorkflowInterface for TraceableWorkflow {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn get_marking(&self, subject: &Object, context: &PhpArray) -> Result<Marking> {
        self.call_inner(
            "getMarking",
            vec![subject_value(subject), Value::Array(context.clone())],
            |w| w.get_marking(subject, context),
            |m| CallReturn::Marking(m.clone()),
        )
    }

    fn can(&self, subject: &Object, transition_name: &str) -> Result<bool> {
        self.call_inner(
            "can",
            vec![subject_value(subject), Value::from(transition_name)],
            |w| w.can(subject, transition_name),
            |b| CallReturn::Bool(*b),
        )
    }

    fn build_transition_blocker_list(
        &self,
        subject: &Object,
        transition_name: &str,
    ) -> Result<TransitionBlockerList> {
        self.call_inner(
            "buildTransitionBlockerList",
            vec![subject_value(subject), Value::from(transition_name)],
            |w| w.build_transition_blocker_list(subject, transition_name),
            |l| CallReturn::TransitionBlockerList(l.clone()),
        )
    }

    fn apply(&self, subject: &Object, transition_name: &str, context: PhpArray) -> Result<Marking> {
        self.call_inner(
            "apply",
            vec![
                subject_value(subject),
                Value::from(transition_name),
                Value::Array(context.clone()),
            ],
            |w| w.apply(subject, transition_name, context),
            |m| CallReturn::Marking(m.clone()),
        )
    }

    fn get_enabled_transitions(&self, subject: &Object) -> Result<Vec<Arc<Transition>>> {
        self.call_inner(
            "getEnabledTransitions",
            vec![subject_value(subject)],
            |w| w.get_enabled_transitions(subject),
            |t| CallReturn::Transitions(t.clone()),
        )
    }

    fn get_enabled_transition(
        &self,
        subject: &Object,
        name: &str,
    ) -> Result<Option<Arc<Transition>>> {
        self.call_inner(
            "getEnabledTransition",
            vec![subject_value(subject), Value::from(name)],
            |w| w.get_enabled_transition(subject, name),
            |t| CallReturn::Transition(t.clone()),
        )
    }

    fn get_name(&self) -> &str {
        self.workflow.get_name()
    }

    fn get_definition(&self) -> &Arc<Definition> {
        self.workflow.get_definition()
    }

    fn get_marking_store(&self) -> &Arc<dyn MarkingStoreInterface> {
        self.workflow.get_marking_store()
    }

    fn get_metadata_store(&self) -> &Arc<dyn MetadataStoreInterface> {
        self.workflow.get_metadata_store()
    }
}

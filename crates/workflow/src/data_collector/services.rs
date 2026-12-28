//! The `data_collector.workflow` service of `FrameworkBundle`'s
//! `workflow_debug.php` in a booted container: a
//! [`WorkflowDataCollector`] over the tagged workflows, and its read-back
//! from a profiler storage.
//!
//! A workflow service is a [`ServiceObject`] of a [`WorkflowInterface`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::object::downcast;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_http_kernel::debug::services::StopwatchObject;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::services::{
    LATE_COLLECTOR, collector_value, register_collector_class,
};

use super::workflow_data_collector::{WorkflowDataCollector, Workflows};
use crate::debug::TraceableWorkflow;
use crate::debug::traceable_workflow::Disabled;
use crate::dependency_injection::services::{ServiceObject, add, argument, type_error};
use crate::dependency_injection::workflow_services::{WORKFLOW_INTERFACE, workflow_of};
use crate::workflow_interface::WorkflowInterface;

/// `iterable $workflows`. The container cannot give the services of a
/// generator while it makes the collector: they are read at each use, as
/// PHP does.
fn workflows(given: Value) -> Option<Workflows> {
    if downcast::<RewindableGenerator>(&given).is_some() {
        return Some(Arc::new(move || {
            downcast::<RewindableGenerator>(&given).map_or_else(Vec::new, |generator| {
                generator
                    .get_iterator()
                    .filter_map(|pair| workflow_of(&pair.ok()?.1))
                    .collect()
            })
        }));
    }
    let workflows: Vec<_> = given.as_array()?.values().filter_map(workflow_of).collect();
    Some(Arc::new(move || workflows.clone()))
}

/// `new WorkflowDataCollector($workflows, $eventDispatcher,
/// $fileLinkFormatter)`.
fn construct(arguments: &PhpArray) -> Result<Value> {
    let class = WorkflowDataCollector::CLASS;
    let method = format!("{class}::__construct");
    let given = argument(arguments, 0, "workflows");
    let workflows = workflows(given.clone())
        .ok_or_else(|| type_error(&method, 0, "workflows", "iterable", &given))?;
    let dispatcher = argument(arguments, 1, "eventDispatcher");
    let dispatcher = full_dispatcher_of(&dispatcher).ok_or_else(|| {
        type_error(
            &method,
            1,
            "eventDispatcher",
            "Symfony\\Contracts\\EventDispatcher\\ListenerIntrospectionInterface",
            &dispatcher,
        )
    })?;
    Ok(collector_value(
        class,
        collector(Box::new(WorkflowDataCollector::with_lazy_workflows(
            workflows, dispatcher,
        ))),
        LATE_COLLECTOR,
        Vec::new(),
        None,
    ))
}

/// `$disabled`, a `?\Closure` (`profiler.is_disabled_state_checker`).
fn disabled(method: &str, value: Value) -> Result<Option<Disabled>> {
    if value.is_null() {
        return Ok(None);
    }
    if Closure::from_value(&value).is_none() {
        return Err(type_error(method, 2, "disabled", "?Closure", &value));
    }
    Ok(Some(Arc::new(move || {
        Closure::from_value(&value)
            .and_then(|closure| closure.invoke(&[]).ok())
            .is_some_and(|disabled| disabled.is_truthy())
    })))
}

/// `new TraceableWorkflow($workflow, $stopwatch, $disabled)`.
fn new_traceable_workflow(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{}::__construct", TraceableWorkflow::CLASS);
    let given = argument(arguments, 0, "workflow");
    let workflow = workflow_of(&given)
        .ok_or_else(|| type_error(&method, 0, "workflow", WORKFLOW_INTERFACE, &given))?;
    let given = argument(arguments, 1, "stopwatch");
    let stopwatch = StopwatchObject::of(&given).ok_or_else(|| {
        type_error(
            &method,
            1,
            "stopwatch",
            "Symfony\\Component\\Stopwatch\\Stopwatch",
            &given,
        )
    })?;
    let disabled = disabled(&method, argument(arguments, 2, "disabled"))?;
    let workflow: Arc<dyn WorkflowInterface> =
        Arc::new(TraceableWorkflow::new(workflow, stopwatch, disabled));
    Ok(ServiceObject::value(
        TraceableWorkflow::CLASS,
        &[WORKFLOW_INTERFACE],
        workflow,
    ))
}

/// Gives the registry the constructors of `WorkflowDataCollector`
/// and `TraceableWorkflow`, and lets
/// profiler storages read it back.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, WorkflowDataCollector::CLASS, &[], construct);
    add(
        registry,
        TraceableWorkflow::CLASS,
        &[WORKFLOW_INTERFACE],
        new_traceable_workflow,
    );
    register_collector_class(
        WorkflowDataCollector::CLASS,
        Arc::new(|data| Box::new(WorkflowDataCollector::from_serialized(data))),
    );
}

//! Port of Tests/RegistryTest.php.
//!
//! Upstream: symfony/workflow Tests/RegistryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
use php2rs_compatibility_tools::value::object::is_instance;
use php2rs_rustfony_workflow::{Definition, InitialPlaces, Registry, Workflow, WorkflowInterface};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::EventDispatcher;

use crate::fixtures::{SUBJECT1, SUBJECT2, std_class, subject1, subject2};

fn workflow(name: &str) -> Arc<dyn WorkflowInterface> {
    let definition = Definition::new(Vec::<&str>::new(), [], InitialPlaces::None, None).unwrap();
    Workflow::new(
        Arc::new(definition),
        None,
        Some(Arc::new(EventDispatcher::new())),
        name,
        None,
    )
    .unwrap()
}

/// `createWorkflowSupportStrategy($supportedClassName)`.
fn strategy(
    class: &'static str,
) -> Arc<dyn php2rs_rustfony_workflow::support_strategy::WorkflowSupportStrategyInterface> {
    Arc::new(move |_: &Arc<dyn WorkflowInterface>, subject: &Object| {
        is_instance(subject.as_ref(), class)
    })
}

/// `setUp()`.
#[fixture]
fn registry() -> Registry {
    let registry = Registry::new();
    registry.add_workflow(workflow("workflow1"), strategy(SUBJECT1));
    registry.add_workflow(workflow("workflow2"), strategy(SUBJECT2));
    registry.add_workflow(workflow("workflow3"), strategy(SUBJECT2));
    registry
}

/// `assertInstanceOf(Workflow::class, $workflow)` and its name.
fn describe(workflow: &Arc<dyn WorkflowInterface>) -> (&str, String) {
    (workflow.class(), workflow.get_name().to_owned())
}

#[rstest]
fn testHasWithMatch(registry: Registry) {
    assert!(registry.has(&subject1(), None).unwrap());
}

#[rstest]
fn testHasWithoutMatch(registry: Registry) {
    assert!(!registry.has(&subject1(), Some("nope")).unwrap());
}

#[rstest]
fn testGetWithSuccess(registry: Registry) {
    let workflows = [
        registry.get(&subject1(), None).unwrap(),
        registry.get(&subject1(), Some("workflow1")).unwrap(),
        registry.get(&subject2(), Some("workflow2")).unwrap(),
    ];
    let described: Vec<(&str, String)> = workflows.iter().map(describe).collect();
    assert_eq!(
        described,
        vec![
            (Workflow::CLASS, "workflow1".to_owned()),
            (Workflow::CLASS, "workflow1".to_owned()),
            (Workflow::CLASS, "workflow2".to_owned()),
        ]
    );
}

#[rstest]
fn testGetWithMultipleMatch(registry: Registry) {
    let error = registry.get(&subject2(), None).err().unwrap();
    assert_eq!(
        (error.class_name(), error.message()),
        (
            "Symfony\\Component\\Workflow\\Exception\\InvalidArgumentException",
            "Too many workflows (workflow2, workflow3) match this subject (Symfony\\Component\\Workflow\\Tests\\Subject2); set a different name on each and use the second (name) argument of this method."
        )
    );
}

#[rstest]
fn testGetWithNoMatch(registry: Registry) {
    let error = registry.get(&std_class(), None).err().unwrap();
    assert_eq!(
        (error.class_name(), error.message()),
        (
            "Symfony\\Component\\Workflow\\Exception\\InvalidArgumentException",
            "Unable to find a workflow for class \"stdClass\"."
        )
    );
}

#[rstest]
fn testAllWithOneMatchWithSuccess(registry: Registry) {
    let workflows = registry.all(&subject1()).unwrap();
    let described: Vec<(&str, String)> = workflows.iter().map(describe).collect();
    assert_eq!(described, vec![(Workflow::CLASS, "workflow1".to_owned())]);
}

#[rstest]
fn testAllWithMultipleMatchWithSuccess(registry: Registry) {
    let workflows = registry.all(&subject2()).unwrap();
    let described: Vec<(&str, String)> = workflows.iter().map(describe).collect();
    assert_eq!(
        described,
        vec![
            (Workflow::CLASS, "workflow2".to_owned()),
            (Workflow::CLASS, "workflow3".to_owned())
        ]
    );
}

#[rstest]
fn testAllWithNoMatch(registry: Registry) {
    assert_eq!(registry.all(&std_class()).unwrap().len(), 0);
}

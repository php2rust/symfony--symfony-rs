//! Port of Tests/DependencyInjection/WorkflowDebugPassTest.php.
//!
//! Upstream: symfony/workflow Tests/DependencyInjection/WorkflowDebugPassTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_workflow::dependency_injection::WorkflowDebugPass;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;

/// A container with the service `workflow.article`.
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .register(
            "workflow.article",
            Some("Symfony\\Component\\Workflow\\Workflow"),
        )
        .unwrap()
        .add_tag("workflow", php_array!["name" => "article"]);
    container
}

#[test]
fn testWorkflowsAreDecoratedWhenTheStopwatchIsAvailable() {
    let mut container = container();
    container
        .register(
            "debug.stopwatch",
            Some("Symfony\\Component\\Stopwatch\\Stopwatch"),
        )
        .unwrap();

    WorkflowDebugPass::new().process(&mut container).unwrap();

    assert!(container.has_definition("debug.workflow.article"));
    let definition = container.get_definition("debug.workflow.article").unwrap();
    assert_eq!(
        Some("Symfony\\Component\\Workflow\\Debug\\TraceableWorkflow"),
        definition.class().as_deref()
    );
    assert_eq!(
        "workflow.article",
        definition.decorated_service().unwrap().id
    );
}

#[test]
fn testWorkflowsAreNotDecoratedWithoutTheStopwatch() {
    let mut container = container();

    WorkflowDebugPass::new().process(&mut container).unwrap();

    assert!(!container.has_definition("debug.workflow.article"));
}

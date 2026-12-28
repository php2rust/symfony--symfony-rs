//! Port of Tests/DataCollector/WorkflowDataCollectorTest.php.
//!
//! The workflows and listeners are those of the `ListenerExtractor` test.
//!
//! Upstream: symfony/workflow Tests/DataCollector/WorkflowDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_workflow::data_collector::WorkflowDataCollector;
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::{Definition, InitialPlaces, Workflow, WorkflowInterface};
use symfony_event_dispatcher::EventDispatcher;
use symfony_http_kernel::data_collector::LateDataCollectorInterface;

use crate::debug::listener_extractor_test::{at, set_up, title};
use crate::workflow_builder::transition;

#[test]
fn test() {
    const CLASS: &str =
        "Symfony\\Component\\Workflow\\Tests\\DataCollector\\WorkflowDataCollectorTest";
    let (workflow1, workflow2, dispatcher) = set_up(CLASS);

    let mut collector = WorkflowDataCollector::new(
        vec![
            workflow1 as Arc<dyn WorkflowInterface>,
            workflow2 as Arc<dyn WorkflowInterface>,
        ],
        dispatcher,
    );

    collector.late_collect();

    let data = Value::Array(collector.get_workflows());

    let dump = |name: &str| {
        at(&at(&data, name), "dump")
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned())
    };
    let listeners = at(&at(&data, "workflow2"), "listeners");
    let descriptions = at(&at(&listeners, "place0"), "workflow.workflow2.leave.a");
    let guard = at(
        &at(
            &at(&listeners, "transition0"),
            "workflow.workflow2.guard.t1",
        ),
        0,
    );
    let noop = format!("{CLASS}::noop()");
    assert_eq!(
        (
            dump("workflow1").starts_with("graph LR\n"),
            at(&at(&data, "workflow1"), "listeners"),
            at(&at(&data, "workflow1"), "description"),
            dump("workflow2").starts_with("graph LR\n"),
            title(&descriptions, 0).contains("Closure"),
            (1..=4).map(|i| title(&descriptions, i)).collect::<Vec<_>>(),
            at(&descriptions, 5),
            at(&guard, "title"),
            at(&guard, "guardExpressions"),
        ),
        (
            true,
            Value::Array(PhpArray::new()),
            Value::Null,
            true,
            true,
            vec![noop.clone(), noop.clone(), noop, "var_dump()".to_owned()],
            Value::Null,
            Value::from(
                "Symfony\\Component\\Workflow\\EventListener\\GuardListener::onTransition()"
            ),
            Value::Array(php_array!["my_expression"]),
        )
    );
}

#[test]
fn testDescriptions() {
    let submit = transition("submit", ["draft"], ["review"]);
    let publish = transition("publish", ["review"], ["published"]);
    let metadata_store = InMemoryMetadataStore::new(
        php_array!["description" => "The blog workflow"],
        php_array![
            "review" => php_array!["description" => "Waiting for a \"go\""],
            "published" => php_array!["description" => ""],
        ],
        vec![
            (
                submit.clone(),
                php_array!["description" => "Ask for a review"],
            ),
            (publish.clone(), php_array!["description" => ""]),
        ],
    );
    let definition = Definition::new(
        ["draft", "review", "published"].map(str::to_owned).to_vec(),
        vec![submit, publish],
        InitialPlaces::None,
        Some(Arc::new(metadata_store)),
    )
    .unwrap();
    let workflow = Workflow::new(Arc::new(definition), None, None, "blog", None).unwrap();

    let mut collector = WorkflowDataCollector::new(
        vec![workflow as Arc<dyn WorkflowInterface>],
        Arc::new(EventDispatcher::new()),
    );
    collector.late_collect();

    let blog = at(&Value::Array(collector.get_workflows()), "blog");
    assert_eq!(Value::from("The blog workflow"), at(&blog, "description"));
    assert_eq!(
        Value::Array(php_array![
            "place1" => "Waiting for a \"go\"",
            "transition0" => "Ask for a review",
        ]),
        at(&blog, "descriptions")
    );
}

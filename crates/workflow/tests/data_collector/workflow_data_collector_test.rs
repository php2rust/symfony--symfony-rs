//! Port of Tests/DataCollector/WorkflowDataCollectorTest.php.
//!
//! The workflows and listeners are those of the `ListenerExtractor` test.
//!
//! Upstream: symfony/workflow Tests/DataCollector/WorkflowDataCollectorTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_http_kernel::data_collector::LateDataCollectorInterface;
use symfony_workflow::WorkflowInterface;
use symfony_workflow::data_collector::WorkflowDataCollector;

use crate::debug::listener_extractor_test::{at, set_up, title};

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

//! Port of Tests/SupportStrategy/InstanceOfSupportStrategyTest.php.
//!
//! Upstream: symfony/workflow Tests/SupportStrategy/InstanceOfSupportStrategyTest.php

use std::sync::Arc;

use php2rs_rustfony_workflow::support_strategy::{
    InstanceOfSupportStrategy, WorkflowSupportStrategyInterface,
};
use php2rs_rustfony_workflow::{Definition, InitialPlaces, Workflow, WorkflowInterface};

use crate::fixtures::strategy_subject1;

/// `$this->createStub(WorkflowInterface::class)`: the strategy does not
/// use the workflow.
fn workflow() -> Arc<dyn WorkflowInterface> {
    let definition = Definition::new(Vec::<&str>::new(), [], InitialPlaces::None, None).unwrap();
    Workflow::new(Arc::new(definition), None, None, Workflow::UNNAMED, None).unwrap()
}

#[test]
fn testSupportsIfClassInstance() {
    let strategy = InstanceOfSupportStrategy::new(
        "Symfony\\Component\\Workflow\\Tests\\SupportStrategy\\Subject1",
    );
    assert!(
        strategy
            .supports(&workflow(), &strategy_subject1())
            .unwrap()
    );
}

#[test]
fn testSupportsIfNotClassInstance() {
    let strategy = InstanceOfSupportStrategy::new(
        "Symfony\\Component\\Workflow\\Tests\\SupportStrategy\\Subject2",
    );
    assert!(
        !strategy
            .supports(&workflow(), &strategy_subject1())
            .unwrap()
    );
}

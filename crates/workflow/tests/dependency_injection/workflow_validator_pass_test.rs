//! Upstream: symfony/workflow Tests/DependencyInjection/WorkflowValidatorPassTest.php
//!
//! The test class `DefinitionValidator` is declared to the container's
//! class registry with a Rust constructor; its static `$called` is per
//! thread (each test runs on its own thread).

use std::cell::Cell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_workflow::dependency_injection::WorkflowValidatorPass;
use php2rs_rustfony_workflow::dependency_injection::services::{
    DEFINITION_VALIDATOR_INTERFACE, definition_validator_value, register_classes,
};
use php2rs_rustfony_workflow::validator::DefinitionValidatorInterface;
use php2rs_rustfony_workflow::{Definition, Result};
use rstest::{fixture, rstest};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::compiler::CompilerPassInterface;

const DEFINITION_VALIDATOR: &str =
    "Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\DefinitionValidator";
const WORKFLOW_INTERFACE: &str = "Symfony\\Component\\Workflow\\WorkflowInterface";

thread_local! {
    /// `DefinitionValidator::$called`.
    static CALLED: Cell<bool> = const { Cell::new(false) };
}

/// `class DefinitionValidator implements DefinitionValidatorInterface`.
struct DefinitionValidator;

impl DefinitionValidatorInterface for DefinitionValidator {
    fn validate(&self, _definition: &Definition, _name: &str) -> Result<()> {
        CALLED.set(true);
        Ok(())
    }
}

/// `setUp()`: the container, whose class registry knows the workflow
/// classes and the test's `DefinitionValidator` (declared in this file).
#[fixture]
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut registry = (*container.class_registry()).clone();
    register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class(DEFINITION_VALIDATOR)
            .with_interfaces(&[DEFINITION_VALIDATOR_INTERFACE])
            .with_file(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/dependency_injection/workflow_validator_pass_test.rs"
            ))
            .with_constructor(|_| {
                Ok(definition_validator_value(
                    DEFINITION_VALIDATOR,
                    Arc::new(DefinitionValidator),
                ))
            }),
    );
    container.set_class_registry(Arc::new(registry));
    container
}

#[rstest]
fn testNothingToDo(mut container: ContainerBuilder) {
    WorkflowValidatorPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!CALLED.get());
}

#[rstest]
fn testValidate(mut container: ContainerBuilder) {
    container
        .register("my.workflow", Some(WORKFLOW_INTERFACE))
        .unwrap()
        .add_tag(
            "workflow",
            php_array![
                "definition_id" => "my.workflow.definition",
                "name" => "my.workflow",
                "definition_validators" => php_array![DEFINITION_VALIDATOR],
            ],
        );

    container
        .register("my.workflow.definition", Some(Definition::CLASS))
        .unwrap()
        .set_arguments(php_array![
            "$places" => PhpArray::new(),
            "$transitions" => PhpArray::new(),
        ]);

    WorkflowValidatorPass::new()
        .process(&mut container)
        .unwrap();

    assert!(CALLED.get());
}

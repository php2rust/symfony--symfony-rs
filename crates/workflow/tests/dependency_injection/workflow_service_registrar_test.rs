//! Port of Tests/DependencyInjection/WorkflowServiceRegistrarTest.php.
//!
//! The classes of the test are declared to the container's class registry.
//!
//! Upstream: symfony/workflow Tests/DependencyInjection/WorkflowServiceRegistrarTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_workflow::WorkflowType;
use php2rs_rustfony_workflow::bundle::WorkflowBundle;
use php2rs_rustfony_workflow::dependency_injection::services::register_classes;
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use rstest::rstest;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{Alias, ContainerBuilder};

use super::attribute_classes::{with_go, workflow_class};
use super::support::{LOGIC_EXCEPTION, assert_compile_fails, compile};

const NS: &str = "Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\";

/// The classes, and the type and name of their workflow.
const WORKFLOW_CLASSES: [(&str, &str, &str); 6] = [
    ("state_machine", "foo", "CollisionFooStateMachine"),
    (
        "state_machine",
        "foo.definition",
        "CollisionDefinitionStateMachine",
    ),
    (
        "state_machine",
        "foo.metadata_store",
        "CollisionMetadataStoreStateMachine",
    ),
    ("workflow", "foo", "CollisionFooWorkflow"),
    ("workflow", "foo.definition", "CollisionDefinitionWorkflow"),
    (
        "workflow",
        "foo.metadata_store",
        "CollisionMetadataStoreWorkflow",
    ),
];

/// `self::WORKFLOW_CLASSES[$type][$name]`.
fn class_of(workflow_type: &str, name: &str) -> String {
    WORKFLOW_CLASSES
        .iter()
        .find(|(t, n, _)| *t == workflow_type && *n == name)
        .map(|(_, _, class)| format!("{NS}{class}"))
        .unwrap()
}

/// `createContainer($workflows, $classes)`.
fn create_container(workflows: PhpArray, classes: &[String]) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut registry = (*container.class_registry()).clone();
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    register_classes(&mut registry);
    for (workflow_type, name, class) in WORKFLOW_CLASSES {
        let mut arguments = php_array!["name" => name];
        if workflow_type == "workflow" {
            arguments.insert("type", WorkflowType::Workflow.to_value());
        }
        registry.add_class(with_go(workflow_class(&format!("{NS}{class}"), arguments)));
    }
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", false).unwrap();
    let bundle = WorkflowBundle::bundle();
    container.register_extension(bundle.get_container_extension().unwrap().unwrap());
    bundle.build(&mut container).unwrap();
    container
        .load_from_extension("workflow", Some(workflows))
        .unwrap();
    for class in classes {
        container
            .register(class, Some(class))
            .unwrap()
            .set_autoconfigured(true);
    }
    container
}

/// `createWorkflow($type)`.
fn create_workflow(workflow_type: &str) -> PhpArray {
    php_array![
        "type" => workflow_type,
        "places" => php_array!["a", "b"],
        "transitions" => php_array!["go" => php_array!["from" => "a", "to" => "b"]],
    ]
}

/// The test expects that `$second` cannot be registered.
#[track_caller]
fn assert_cannot_register(container: ContainerBuilder, second: &str, service_id: &str) {
    assert_compile_fails(
        container,
        LOGIC_EXCEPTION,
        &format!(
            "Cannot register workflow \"{second}\": service ID \"{service_id}\" already exists."
        ),
    );
}

/// `provideCollidingWorkflowNames()`: the type and the suffix, and whether
/// the names are reversed.
fn colliding_names(suffix: &str, reversed: bool) -> (String, String) {
    let names = ("foo".to_owned(), format!("foo.{suffix}"));
    if reversed { (names.1, names.0) } else { names }
}

#[rstest]
fn testConfiguredWorkflowsCannotOverwriteEachOther(
    #[values("state_machine", "workflow")] workflow_type: &str,
    #[values("definition", "metadata_store")] suffix: &str,
    #[values(false, true)] reversed: bool,
) {
    let (first, second) = colliding_names(suffix, reversed);
    let container = create_container(
        php_array![
            first.as_str() => create_workflow(workflow_type),
            second.as_str() => create_workflow(workflow_type),
        ],
        &[],
    );

    assert_cannot_register(container, &second, &format!("{workflow_type}.foo.{suffix}"));
}

#[rstest]
fn testAttributedWorkflowsCannotOverwriteEachOther(
    #[values("state_machine", "workflow")] workflow_type: &str,
    #[values("definition", "metadata_store")] suffix: &str,
    #[values(false, true)] reversed: bool,
) {
    let (first, second) = colliding_names(suffix, reversed);
    let container = create_container(
        PhpArray::new(),
        &[
            class_of(workflow_type, &first),
            class_of(workflow_type, &second),
        ],
    );

    assert_cannot_register(container, &second, &format!("{workflow_type}.foo.{suffix}"));
}

#[rstest]
fn testAttributedWorkflowsCannotOverwriteConfiguredWorkflows(
    #[values("state_machine", "workflow")] workflow_type: &str,
    #[values("definition", "metadata_store")] suffix: &str,
    #[values(false, true)] reversed: bool,
) {
    let (first, second) = colliding_names(suffix, reversed);
    let container = create_container(
        php_array![first.as_str() => create_workflow(workflow_type)],
        &[class_of(workflow_type, &second)],
    );

    assert_cannot_register(container, &second, &format!("{workflow_type}.foo.{suffix}"));
}

#[rstest]
#[case("workflow", "registry", "workflow.registry")]
#[case("workflow", "abstract", "workflow.abstract")]
#[case("state_machine", "abstract", "state_machine.abstract")]
fn testWorkflowsCannotOverwriteServicesOfTheBundle(
    #[case] workflow_type: &str,
    #[case] name: &str,
    #[case] service_id: &str,
) {
    let container = create_container(php_array![name => create_workflow(workflow_type)], &[]);

    assert_cannot_register(container, name, service_id);
}

#[rstest]
#[case("state_machine")]
#[case("workflow")]
fn testWorkflowsSharingAnAutowiringAliasAreRegistered(#[case] workflow_type: &str) {
    let mut container = create_container(
        php_array![
            "foo.bar" => create_workflow(workflow_type),
            "foo_bar" => create_workflow(workflow_type),
        ],
        &[],
    );
    for name in ["foo.bar", "foo_bar"] {
        container
            .set_alias(
                &format!("test.{name}"),
                Alias::new(format!("{workflow_type}.{name}"), true),
            )
            .unwrap();
    }

    compile(&mut container);

    for name in ["foo.bar", "foo_bar"] {
        assert_eq!(
            Value::from(name),
            container
                .find_definition(&format!("test.{name}"))
                .unwrap()
                .argument(3_i64)
                .unwrap()
        );
    }
}

#[test]
fn testTheAppCanOverrideAServiceOfAConfiguredWorkflow() {
    let mut container =
        create_container(php_array!["foo" => create_workflow("state_machine")], &[]);
    container
        .register(
            "state_machine.foo.metadata_store",
            Some(InMemoryMetadataStore::CLASS),
        )
        .unwrap()
        .set_arguments(php_array![php_array!["title" => "app"]])
        .set_public(true);

    compile(&mut container);

    assert_eq!(
        php_array![php_array!["title" => "app"]],
        container
            .get_definition("state_machine.foo.metadata_store")
            .unwrap()
            .arguments()
    );
}

//! The service definitions of `Resources/config/workflow.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Resources/config/workflow.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_locator,
};

const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\Workflow\\EventListener\\ExpressionLanguage";
const METHOD_MARKING_STORE: &str = "Symfony\\Component\\Workflow\\MarkingStore\\MethodMarkingStore";
const REGISTRY: &str = "Symfony\\Component\\Workflow\\Registry";
const STATE_MACHINE: &str = "Symfony\\Component\\Workflow\\StateMachine";
const WORKFLOW: &str = "Symfony\\Component\\Workflow\\Workflow";
const WORKFLOW_DUMP_COMMAND: &str = "Symfony\\Component\\Workflow\\Command\\WorkflowDumpCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("workflow.abstract"), Some(WORKFLOW))?
        .args(php_array![
            abstract_arg("workflow definition"),
            abstract_arg("marking store"),
            service("event_dispatcher").ignore_on_invalid(),
            abstract_arg("workflow name"),
            abstract_arg("events to dispatch")
        ])?
        .r#abstract(true)?;
    services
        .set(Some("state_machine.abstract"), Some(STATE_MACHINE))?
        .args(php_array![
            abstract_arg("workflow definition"),
            abstract_arg("marking store"),
            service("event_dispatcher").ignore_on_invalid(),
            abstract_arg("workflow name"),
            abstract_arg("events to dispatch")
        ])?
        .r#abstract(true)?;
    services
        .set(
            Some("workflow.marking_store.method"),
            Some(METHOD_MARKING_STORE),
        )?
        .r#abstract(true)?;
    services.set(Some("workflow.registry"), Some(REGISTRY))?;
    services.alias(REGISTRY, "workflow.registry")?;
    services
        .set(
            Some("workflow.security.expression_language"),
            Some(EXPRESSION_LANGUAGE),
        )?
        .args(php_array![
            service("cache.workflow_expression_language").null_on_invalid()
        ])?;
    services
        .set(Some("cache.workflow_expression_language"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("console.command.workflow_dump"),
            Some(WORKFLOW_DUMP_COMMAND),
        )?
        .args(php_array![
            tagged_locator("workflow", Some("name"), PhpArray::new(), true),
            service("event_dispatcher").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}

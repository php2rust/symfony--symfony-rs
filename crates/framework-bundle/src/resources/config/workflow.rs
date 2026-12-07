//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\workflow.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/workflow.php

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("workflow.abstract"),
            Some("Symfony\\Component\\Workflow\\Workflow"),
        )?
        .args(php_array![
            abstract_arg("workflow definition"),
            abstract_arg("marking store"),
            service("event_dispatcher").ignore_on_invalid(),
            abstract_arg("workflow name"),
            abstract_arg("events to dispatch"),
        ])?
        .r#abstract(true)?;
    services
        .set(
            Some("state_machine.abstract"),
            Some("Symfony\\Component\\Workflow\\StateMachine"),
        )?
        .args(php_array![
            abstract_arg("workflow definition"),
            abstract_arg("marking store"),
            service("event_dispatcher").ignore_on_invalid(),
            abstract_arg("workflow name"),
            abstract_arg("events to dispatch"),
        ])?
        .r#abstract(true)?;
    services
        .set(
            Some("workflow.marking_store.method"),
            Some("Symfony\\Component\\Workflow\\MarkingStore\\MethodMarkingStore"),
        )?
        .r#abstract(true)?;
    services.set(
        Some("workflow.registry"),
        Some("Symfony\\Component\\Workflow\\Registry"),
    )?;
    services.alias(
        "Symfony\\Component\\Workflow\\Registry",
        "workflow.registry",
    )?;
    services.set(
        Some("workflow.security.expression_language"),
        Some("Symfony\\Component\\Workflow\\EventListener\\ExpressionLanguage"),
    )?;

    Ok(())
}

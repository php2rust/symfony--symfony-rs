//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\workflow_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/workflow_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("data_collector.workflow"),
            Some("Symfony\\Component\\Workflow\\DataCollector\\WorkflowDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/workflow.html.twig",
                "id" => "workflow",
            ],
        )?
        .args(php_array![
            tagged_iterator("workflow", Some("name"), PhpArray::new(), true),
            service("event_dispatcher"),
            service("debug.file_link_formatter"),
        ])?;

    Ok(())
}

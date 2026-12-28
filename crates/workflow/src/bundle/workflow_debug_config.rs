//! The service definitions of `Resources/config/workflow_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Resources/config/workflow_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

const WORKFLOW_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Workflow\\DataCollector\\WorkflowDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("data_collector.workflow"), Some(WORKFLOW_DATA_COLLECTOR))?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/workflow.html.twig", "id" => "workflow"])?.args(php_array![tagged_iterator("workflow", Some("name"), PhpArray::new(), true), service("event_dispatcher"), service("debug.file_link_formatter").null_on_invalid()])?.tag("container.remove_if_missing", php_array!["service" => "profiler"])?;

    Ok(())
}

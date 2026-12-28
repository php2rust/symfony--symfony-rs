//! The service definitions of `Resources/config/validator_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Resources/config/validator_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{InvalidBehavior, Result};

const TRACEABLE_VALIDATOR: &str = "Symfony\\Component\\Validator\\Validator\\TraceableValidator";
const VALIDATOR_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Validator\\DataCollector\\ValidatorDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("debug.validator"), Some(TRACEABLE_VALIDATOR))?
        .decorate(Some("validator"), None, 255, InvalidBehavior::Exception)?
        .args(php_array![
            service("debug.validator.inner"),
            service("profiler.is_disabled_state_checker").null_on_invalid()
        ])?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "profiler"],
        )?;
    services.set(Some("data_collector.validator"), Some(VALIDATOR_DATA_COLLECTOR))?.args(php_array![service("debug.validator")])?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/validator.html.twig", "id" => "validator", "priority" => 320])?.tag("container.remove_if_missing", php_array!["service" => "profiler"])?;

    Ok(())
}

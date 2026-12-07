//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\validator_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/validator_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::php_array;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("debug.validator"),
            Some("Symfony\\Component\\Validator\\Validator\\TraceableValidator"),
        )?
        .decorate(Some("validator"), None, 255, InvalidBehavior::Exception)?
        .args(php_array![
            service("debug.validator.inner"),
            service("profiler.is_disabled_state_checker").null_on_invalid(),
        ])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("data_collector.validator"),
            Some("Symfony\\Component\\Validator\\DataCollector\\ValidatorDataCollector"),
        )?
        .args(php_array![service("debug.validator")])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/validator.html.twig",
                "id" => "validator",
                "priority" => 320,
            ],
        )?;

    Ok(())
}

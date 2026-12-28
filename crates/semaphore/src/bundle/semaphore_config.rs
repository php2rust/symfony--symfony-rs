//! The service definitions of `Resources/config/semaphore.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/semaphore Resources/config/semaphore.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

const SEMAPHORE_FACTORY: &str = "Symfony\\Component\\Semaphore\\SemaphoreFactory";
const SEMAPHORE_KEY_NORMALIZER: &str =
    "Symfony\\Component\\Semaphore\\Serializer\\SemaphoreKeyNormalizer";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("semaphore.factory.abstract"), Some(SEMAPHORE_FACTORY))?
        .r#abstract(true)?
        .args(php_array![abstract_arg("Store")])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "semaphore"])?;
    services
        .set(
            Some("serializer.normalizer.semaphore_key"),
            Some(SEMAPHORE_KEY_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?;

    Ok(())
}

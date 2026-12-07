//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\semaphore.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/semaphore.php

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
            Some("semaphore.factory.abstract"),
            Some("Symfony\\Component\\Semaphore\\SemaphoreFactory"),
        )?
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
            Some("Symfony\\Component\\Semaphore\\Serializer\\SemaphoreKeyNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?;

    Ok(())
}

//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\uid.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/uid.php

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("ulid.factory"),
        Some("Symfony\\Component\\Uid\\Factory\\UlidFactory"),
    )?;
    services.alias(
        "Symfony\\Component\\Uid\\Factory\\UlidFactory",
        "ulid.factory",
    )?;
    services.set(
        Some("uuid.factory"),
        Some("Symfony\\Component\\Uid\\Factory\\UuidFactory"),
    )?;
    services.alias(
        "Symfony\\Component\\Uid\\Factory\\UuidFactory",
        "uuid.factory",
    )?;
    services
        .set(Some("name_based_uuid.factory"), Some("Symfony\\Component\\Uid\\Factory\\NameBasedUuidFactory"))?
        .factory(php_array![service("uuid.factory"), "nameBased"])?
        .args(php_array![
            abstract_arg("Please set the \"framework.uid.name_based_uuid_namespace\" configuration option to use the \"name_based_uuid.factory\" service"),
        ])?;
    services.alias(
        "Symfony\\Component\\Uid\\Factory\\NameBasedUuidFactory",
        "name_based_uuid.factory",
    )?;
    services
        .set(
            Some("random_based_uuid.factory"),
            Some("Symfony\\Component\\Uid\\Factory\\RandomBasedUuidFactory"),
        )?
        .factory(php_array![service("uuid.factory"), "randomBased"])?;
    services.alias(
        "Symfony\\Component\\Uid\\Factory\\RandomBasedUuidFactory",
        "random_based_uuid.factory",
    )?;
    services
        .set(
            Some("time_based_uuid.factory"),
            Some("Symfony\\Component\\Uid\\Factory\\TimeBasedUuidFactory"),
        )?
        .factory(php_array![service("uuid.factory"), "timeBased"])?;
    services.alias(
        "Symfony\\Component\\Uid\\Factory\\TimeBasedUuidFactory",
        "time_based_uuid.factory",
    )?;
    services
        .set(
            Some("uuid47_transformer"),
            Some("Symfony\\Component\\Uid\\Uuid47Transformer"),
        )?
        .args(php_array![param("kernel.secret")])?;
    services.alias(
        "Symfony\\Component\\Uid\\Uuid47Transformer",
        "uuid47_transformer",
    )?;

    Ok(())
}

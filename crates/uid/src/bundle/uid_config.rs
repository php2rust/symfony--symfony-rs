//! The service definitions of `Resources/config/uid.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Resources/config/uid.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

const NAME_BASED_UUID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\NameBasedUuidFactory";
const RANDOM_BASED_UUID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\RandomBasedUuidFactory";
const TIME_BASED_UUID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\TimeBasedUuidFactory";
const UID_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UidValueResolver";
const ULID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\UlidFactory";
const UUID47_TRANSFORMER: &str = "Symfony\\Component\\Uid\\Uuid47Transformer";
const UUID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\UuidFactory";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("ulid.factory"), Some(ULID_FACTORY))?;
    services.alias(ULID_FACTORY, "ulid.factory")?;
    services.set(Some("uuid.factory"), Some(UUID_FACTORY))?;
    services.alias(UUID_FACTORY, "uuid.factory")?;
    services
        .set(
            Some("name_based_uuid.factory"),
            Some(NAME_BASED_UUID_FACTORY),
        )?
        .factory(php_array![service("uuid.factory"), "nameBased"])?
        .args(php_array![abstract_arg(concat!(
            "Please set the \"uid.name_based_uuid_namespace\" configuration ",
            "option to use the \"name_based_uuid.factory\" service"
        ))])?;
    services.alias(NAME_BASED_UUID_FACTORY, "name_based_uuid.factory")?;
    services
        .set(
            Some("random_based_uuid.factory"),
            Some(RANDOM_BASED_UUID_FACTORY),
        )?
        .factory(php_array![service("uuid.factory"), "randomBased"])?;
    services.alias(RANDOM_BASED_UUID_FACTORY, "random_based_uuid.factory")?;
    services
        .set(
            Some("time_based_uuid.factory"),
            Some(TIME_BASED_UUID_FACTORY),
        )?
        .factory(php_array![service("uuid.factory"), "timeBased"])?;
    services.alias(TIME_BASED_UUID_FACTORY, "time_based_uuid.factory")?;
    services
        .set(Some("uuid47_transformer"), Some(UUID47_TRANSFORMER))?
        .args(php_array![param("kernel.secret")])?;
    services.alias(UUID47_TRANSFORMER, "uuid47_transformer")?;
    services
        .set(Some("argument_resolver.uid"), Some(UID_VALUE_RESOLVER))?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 100, "name" => UID_VALUE_RESOLVER],
        )?;

    Ok(())
}

//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\lock.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/lock.php

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("lock.store.combined.abstract"),
            Some("Symfony\\Component\\Lock\\Store\\CombinedStore"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("List of stores"),
            service("lock.strategy.majority"),
        ])?;
    services.set(
        Some("lock.strategy.majority"),
        Some("Symfony\\Component\\Lock\\Strategy\\ConsensusStrategy"),
    )?;
    services
        .set(
            Some("lock.factory.abstract"),
            Some("Symfony\\Component\\Lock\\LockFactory"),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("Store")])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "lock"])?;
    services
        .set(
            Some("serializer.normalizer.lock_key"),
            Some("Symfony\\Component\\Lock\\Serializer\\LockKeyNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?;
    services
        .set(
            Some(".lock.flock.store"),
            Some("Symfony\\Component\\Lock\\Store\\FlockStore"),
        )?
        .args(php_array![
            inline_service(Some("string"))
                .factory("implode")?
                .args(php_array![
                    "/",
                    php_array![
                        inline_service(Some("string")).factory("sys_get_temp_dir")?,
                        "symfony-lock",
                        inline_service(Some("string"))
                            .factory("hash")?
                            .args(php_array!["xxh64", "%kernel.project_dir%",])?,
                    ],
                ])?,
        ])?;
    services
        .set(
            Some(".lock.semaphore.store"),
            Some("Symfony\\Component\\Lock\\Store\\SemaphoreStore"),
        )?
        .args(php_array!["%kernel.project_dir%"])?;

    Ok(())
}

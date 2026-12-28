//! The service definitions of `Resources/config/lock.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lock Resources/config/lock.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, service,
};

const COMBINED_STORE: &str = "Symfony\\Component\\Lock\\Store\\CombinedStore";
const CONSENSUS_STRATEGY: &str = "Symfony\\Component\\Lock\\Strategy\\ConsensusStrategy";
const FLOCK_STORE: &str = "Symfony\\Component\\Lock\\Store\\FlockStore";
const LOCK_FACTORY: &str = "Symfony\\Component\\Lock\\LockFactory";
const LOCK_KEY_NORMALIZER: &str = "Symfony\\Component\\Lock\\Serializer\\LockKeyNormalizer";
const SEMAPHORE_STORE: &str = "Symfony\\Component\\Lock\\Store\\SemaphoreStore";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("lock.store.combined.abstract"), Some(COMBINED_STORE))?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("List of stores"),
            service("lock.strategy.majority")
        ])?;
    services.set(Some("lock.strategy.majority"), Some(CONSENSUS_STRATEGY))?;
    services
        .set(Some("lock.factory.abstract"), Some(LOCK_FACTORY))?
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
            Some(LOCK_KEY_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?;
    services
        .set(Some(".lock.flock.store"), Some(FLOCK_STORE))?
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
                            .args(php_array!["xxh64", "%kernel.project_dir%"])?
                    ]
                ])?
        ])?;
    services
        .set(Some(".lock.flock+remove.store"), Some(FLOCK_STORE))?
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
                            .args(php_array!["xxh64", "%kernel.project_dir%"])?
                    ]
                ])?,
            true
        ])?;
    services
        .set(Some(".lock.semaphore.store"), Some(SEMAPHORE_STORE))?
        .args(php_array!["%kernel.project_dir%"])?;

    Ok(())
}

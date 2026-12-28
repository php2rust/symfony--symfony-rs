//! The service definitions of `Resources/config/console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_locator,
};

const CACHE_POOL_CLEAR_COMMAND: &str = "Symfony\\Component\\Cache\\Command\\CachePoolClearCommand";
const CACHE_POOL_DELETE_COMMAND: &str =
    "Symfony\\Component\\Cache\\Command\\CachePoolDeleteCommand";
const CACHE_POOL_INVALIDATE_TAGS_COMMAND: &str =
    "Symfony\\Component\\Cache\\Command\\CachePoolInvalidateTagsCommand";
const CACHE_POOL_LIST_COMMAND: &str = "Symfony\\Component\\Cache\\Command\\CachePoolListCommand";
const CACHE_POOL_PRUNE_COMMAND: &str = "Symfony\\Component\\Cache\\Command\\CachePoolPruneCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("console.command.cache_pool_clear"),
            Some(CACHE_POOL_CLEAR_COMMAND),
        )?
        .args(php_array![
            service("service_container"),
            service("cache.global_clearer")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_prune"),
            Some(CACHE_POOL_PRUNE_COMMAND),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_invalidate_tags"),
            Some(CACHE_POOL_INVALIDATE_TAGS_COMMAND),
        )?
        .args(php_array![tagged_locator(
            "cache.taggable",
            Some("pool"),
            PhpArray::new(),
            true
        )])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_delete"),
            Some(CACHE_POOL_DELETE_COMMAND),
        )?
        .args(php_array![service("cache.global_clearer")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.cache_pool_list"),
            Some(CACHE_POOL_LIST_COMMAND),
        )?
        .args(php_array![Value::Null])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}

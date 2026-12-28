//! The service definitions of `Resources/config/cache_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/cache_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const CACHE_POOL_CLEARER_CACHE_WARMER: &str =
    "Symfony\\Component\\Cache\\CacheWarmer\\CachePoolClearerCacheWarmer";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("cache_pool_clearer.cache_warmer"),
            Some(CACHE_POOL_CLEARER_CACHE_WARMER),
        )?
        .args(php_array![
            service("cache.system_clearer"),
            php_array!["cache.validator", "cache.serializer"]
        ])?
        .tag("kernel.cache_warmer", php_array!["priority" => 64])?;

    Ok(())
}

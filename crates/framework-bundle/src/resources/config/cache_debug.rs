//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\cache_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/cache_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    // CacheWarmer used in dev to clear cache pool
    services
        .set(
            Some("cache_pool_clearer.cache_warmer"),
            Some("Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\CachePoolClearerCacheWarmer"),
        )?
        .args(php_array![
            service("cache.system_clearer"),
            php_array!["cache.validator", "cache.serializer"],
        ])?
        .tag("kernel.cache_warmer", php_array!["priority" => 64])?;

    Ok(())
}

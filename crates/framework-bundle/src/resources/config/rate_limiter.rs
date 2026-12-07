//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\rate_limiter.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/rate_limiter.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, tagged_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("cache.rate_limiter"), None)?
        .parent("cache.app")?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(
            Some("limiter"),
            Some("Symfony\\Component\\RateLimiter\\RateLimiterFactory"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("config"),
            abstract_arg("storage"),
            Value::Null,
        ])?;
    services
        .set(
            Some("rate_limiter.attribute_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\RateLimitAttributeListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .args(php_array![tagged_locator(
            "rate_limiter",
            Some("name"),
            PhpArray::new(),
            true
        ),])?;

    Ok(())
}

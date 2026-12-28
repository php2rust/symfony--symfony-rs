//! The service definitions of `Resources/config/rate_limiter.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Resources/config/rate_limiter.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, abstract_arg};

const RATE_LIMITER_BUILDER: &str = "Symfony\\Component\\RateLimiter\\RateLimiterBuilder";
const RATE_LIMITER_FACTORY: &str = "Symfony\\Component\\RateLimiter\\RateLimiterFactory";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("cache.rate_limiter"), None)?
        .parent("cache.app")?
        .tag("cache.pool", PhpArray::new())?
        .tag("kernel.test_state", php_array!["method" => "clear"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.app"],
        )?;
    services
        .set(Some("limiter"), Some(RATE_LIMITER_FACTORY))?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("config"),
            abstract_arg("storage"),
            Value::Null
        ])?;
    services
        .set(Some("limiter_builder"), Some(RATE_LIMITER_BUILDER))?
        .args(php_array![abstract_arg("storage"), Value::Null])?;

    Ok(())
}

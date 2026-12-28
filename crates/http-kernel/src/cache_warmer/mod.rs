//! Port of Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerAggregate.php,
//! with the class names of CacheWarmerInterface.php and
//! WarmableInterface.php, and the class metadata a container creates the
//! aggregate from.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel CacheWarmer/CacheWarmerAggregate.php CacheWarmer/CacheWarmerInterface.php CacheWarmer/WarmableInterface.php

#[expect(
    clippy::module_inception,
    reason = "CacheWarmer.php in the CacheWarmer directory"
)]
mod cache_warmer;
mod cache_warmer_aggregate;
pub mod expression_collector;

pub use cache_warmer::write_cache_file;
pub use cache_warmer_aggregate::{CACHE_WARMER_AGGREGATE, CacheWarmerAggregate};
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::array::Key;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// `Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerInterface`.
pub const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";

/// `Symfony\Component\HttpKernel\CacheWarmer\WarmableInterface`.
pub const WARMABLE_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface";

/// The constructor of `CacheWarmerAggregate` for a container's class
/// registry: `new CacheWarmerAggregate($warmers = [], $debug = false,
/// $deprecationLogsFilepath = null)`, by position or by name. The
/// metadata the registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CACHE_WARMER_AGGREGATE)
        .map_or_else(
            || {
                ClassMetadata::class(CACHE_WARMER_AGGREGATE)
                    .with_interfaces(&[CACHE_WARMER_INTERFACE])
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let argument = |i: i64, name: &str| {
                arguments
                    .get(&Key::Int(i))
                    .or_else(|| arguments.get(&Key::from(name)))
                    .cloned()
            };
            let warmers = argument(0, "warmers").unwrap_or_else(|| {
                Value::Array(php2rs_compatibility_tools::value::PhpArray::new())
            });
            let debug = argument(1, "debug").is_some_and(|v| v.is_truthy());
            let path = argument(2, "deprecationLogsFilepath")
                .filter(|v| !v.is_null())
                .and_then(|v| v.to_php_string())
                .map(|s| s.to_string_lossy().into_owned());
            Ok(Value::new_object(CacheWarmerAggregate::new(
                warmers, debug, path,
            )))
        });
    registry.add_class(class);
}

//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\RouterCacheWarmer.php,
//! with the class metadata a container creates it from.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/RouterCacheWarmer.php

mod router_cache_warmer;

use php_value::Value;
use php_value::array::Key;
pub use router_cache_warmer::{ROUTER_CACHE_WARMER, RouterCacheWarmer};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_http_kernel::cache_warmer::CACHE_WARMER_INTERFACE;

/// The constructors of `FrameworkBundle`'s run-time classes this port has,
/// for a container's class registry: `new RouterCacheWarmer($container)`,
/// by position or by name. The metadata the registry already has
/// (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(ROUTER_CACHE_WARMER)
        .map_or_else(
            || {
                ClassMetadata::class(ROUTER_CACHE_WARMER)
                    .with_interfaces(&[
                        CACHE_WARMER_INTERFACE,
                        "Symfony\\Contracts\\Service\\ServiceSubscriberInterface",
                    ])
                    .with_method(
                        MethodMetadata::public("getSubscribedServices")
                            .with_static(true)
                            .with_return_type("array")
                            .with_returns(Value::Array(
                                RouterCacheWarmer::get_subscribed_services(),
                            )),
                    )
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let container = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("container")))
                .cloned()
                .unwrap_or_default();
            Ok(Value::new_object(RouterCacheWarmer::new(container)))
        });
    registry.add_class(class);
}
